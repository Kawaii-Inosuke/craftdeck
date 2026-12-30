//! What CraftDeck asks of the operating system: one copy at a time, starting with Windows, and
//! reading an app's version (Windows: the exe's version details; Mac: the bundle's Info.plist).
//! The rest are no-ops on a Mac for now (Windows comes first).

use std::path::Path;

/// The value CraftDeck writes under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub const RUN_VALUE_NAME: &str = "CraftDeck";
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The Run value's text for CraftDeck at `exe`: the path in quotes, as Windows expects for paths
/// with spaces.
pub fn run_value(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, GetLastError, HWND, LPARAM};
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW};
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsIconic, IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindow};

    fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
    }

    /// `true` when this is the only CraftDeck running for this person. Otherwise brings the other
    /// one's window to the front and returns `false`. The mutex lives until the process ends.
    pub fn first_instance(window_title: &str) -> bool {
        let name = wide(r"Local\CraftDeck.SingleInstance");
        // SAFETY: plain Win32 calls with valid, NUL-terminated strings; the handle is kept open on
        // purpose for the life of the process.
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if h.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
                return true;
            }
            let hwnd = find_window(window_title);
            if !hwnd.is_null() {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
        }
        false
    }

    /// The visible top-level window whose title is exactly `title` (case matters, so a folder
    /// window called "craftdeck" is not it).
    fn find_window(title: &str) -> HWND {
        struct Search {
            want: Vec<u16>,
            found: HWND,
        }
        unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
            // SAFETY: `data` is the `Search` passed to EnumWindows below, alive for the call.
            let s = unsafe { &mut *(data as *mut Search) };
            let mut buf = [0u16; 64];
            // SAFETY: the buffer and its length match.
            let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
            if n > 0 && buf[..n as usize] == s.want[..] && unsafe { IsWindowVisible(hwnd) } != 0 {
                s.found = hwnd;
                return 0;
            }
            1
        }
        let mut s = Search { want: OsStr::new(title).encode_wide().collect(), found: std::ptr::null_mut() };
        // SAFETY: the callback only uses `s` while EnumWindows runs.
        unsafe { EnumWindows(Some(each), &mut s as *mut Search as LPARAM) };
        s.found
    }

    /// The full paths of the running programs whose file name is one of `names` (`lumen.exe`).
    /// A program whose path can't be read is left out.
    pub fn running_programs(names: &[&str]) -> Vec<std::path::PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
        let mut out = Vec::new();
        // SAFETY: the snapshot and process handles are closed here; every buffer's length is passed
        // with it, and the names are read only up to their NUL.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return out;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snap, &mut e) != 0;
            while more {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                let name = String::from_utf16_lossy(&e.szExeFile[..len]);
                if names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
                    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                    if !h.is_null() {
                        let mut buf = [0u16; 2048];
                        let mut n = buf.len() as u32;
                        if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0 {
                            out.push(std::path::PathBuf::from(std::ffi::OsString::from_wide(&buf[..n as usize])));
                        }
                        CloseHandle(h);
                    }
                }
                more = Process32NextW(snap, &mut e) != 0;
            }
            CloseHandle(snap);
        }
        out
    }

    /// Hands CraftDeck's unused memory pages back to Windows (they come back on demand).
    pub fn trim_memory() {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        // SAFETY: the pseudo-handle of this process; usize::MAX for both sizes means "trim".
        unsafe {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    /// Adds or removes the Run value that starts CraftDeck when Windows starts.
    pub fn set_start_with_windows(on: bool, exe: &Path) -> Result<(), String> {
        let key = wide(super::RUN_KEY);
        let name = wide(super::RUN_VALUE_NAME);
        // SAFETY: valid NUL-terminated strings; the data pointer and its byte length match.
        let status = unsafe {
            if on {
                let data = wide(super::run_value(exe));
                RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32)
            } else {
                let s = RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
                if s == ERROR_FILE_NOT_FOUND { 0 } else { s }
            }
        };
        if status == 0 { Ok(()) } else { Err(format!("Windows said no (code {status})")) }
    }

    /// The product version in the exe's version details (`0.21.1`), without trailing `.0`s.
    pub fn file_version(exe: &Path) -> Option<String> {
        let path = wide(exe);
        // SAFETY: the buffer is as large as Windows asked for; VerQueryValueW points into it and
        // is only read while it lives, after checking the reported length.
        unsafe {
            let size = GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut());
            if size == 0 {
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            if GetFileVersionInfoW(path.as_ptr(), 0, size, buf.as_mut_ptr().cast()) == 0 {
                return None;
            }
            let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut len = 0u32;
            let root = wide("\\");
            if VerQueryValueW(buf.as_ptr().cast(), root.as_ptr(), &mut ptr, &mut len) == 0
                || ptr.is_null()
                || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
            {
                return None;
            }
            let info = &*(ptr as *const VS_FIXEDFILEINFO);
            if info.dwSignature != 0xFEEF04BD {
                return None;
            }
            let parts = [
                info.dwProductVersionMS >> 16,
                info.dwProductVersionMS & 0xFFFF,
                info.dwProductVersionLS >> 16,
                info.dwProductVersionLS & 0xFFFF,
            ];
            Some(super::version_text(parts))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub fn first_instance(_window_title: &str) -> bool {
        true
    }

    pub fn set_start_with_windows(_on: bool, _exe: &Path) -> Result<(), String> {
        Err("Starting with the computer works on Windows for now.".into())
    }

    /// On a Mac, the version in the app bundle's `Info.plist` (`CFBundleShortVersionString`).
    pub fn file_version(exe: &Path) -> Option<String> {
        let bundle = crate::apps::bundle_of(exe)?;
        let text = std::fs::read_to_string(bundle.join("Contents").join("Info.plist")).ok()?;
        super::plist_string(&text, "CFBundleShortVersionString").filter(|v| !v.is_empty())
    }

    /// The full paths of the running programs whose file name is one of `names`, from `ps` (on a
    /// Mac its `comm` column is the program's full path).
    pub fn running_programs(names: &[&str]) -> Vec<std::path::PathBuf> {
        let Ok(out) = std::process::Command::new("/bin/ps").args(["-axww", "-o", "comm="]).stdin(std::process::Stdio::null()).output() else {
            return Vec::new();
        };
        super::programs_named(&String::from_utf8_lossy(&out.stdout), names)
    }

    pub fn trim_memory() {}
}

pub use imp::{file_version, first_instance, running_programs, trim_memory};

/// Adds or removes the value that starts CraftDeck with Windows. In the testing sandbox
/// ([`crate::paths::sandbox`]) nothing is written.
pub fn set_start_with_windows(on: bool, exe: &Path) -> Result<(), String> {
    if crate::paths::sandbox().is_some() {
        return Ok(());
    }
    imp::set_start_with_windows(on, exe)
}

/// The text of `<key>key</key><string>…</string>` in an XML property list (what the Mac
/// packaging writes); `None` when it isn't there.
#[cfg_attr(windows, allow(dead_code))]
pub fn plist_string(xml: &str, key: &str) -> Option<String> {
    let after = &xml[xml.find(&format!("<key>{key}</key>"))? + key.len() + 11..];
    let after = after.trim_start().strip_prefix("<string>")?;
    Some(after[..after.find("</string>")?].trim().to_string())
}

/// The lines of `ps -o comm=` output that are full paths to a program named one of `names`.
#[cfg_attr(windows, allow(dead_code))]
pub fn programs_named(ps: &str, names: &[&str]) -> Vec<std::path::PathBuf> {
    ps.lines()
        .map(str::trim)
        .filter(|l| l.starts_with('/') && Path::new(l).file_name().is_some_and(|f| names.iter().any(|n| f == *n)))
        .map(std::path::PathBuf::from)
        .collect()
}

/// `[0, 21, 1, 0]` as `0.21.1`: the last part only when it isn't 0.
pub fn version_text(parts: [u32; 4]) -> String {
    let keep = if parts[3] == 0 { 3 } else { 4 };
    parts[..keep].iter().map(u32::to_string).collect::<Vec<_>>().join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_value_quotes_the_path() {
        let exe = Path::new(r"C:\Users\Ana Ruiz\AppData\Local\Programs\CraftDeck\CraftDeck\craftdeck.exe");
        assert_eq!(run_value(exe), r#""C:\Users\Ana Ruiz\AppData\Local\Programs\CraftDeck\CraftDeck\craftdeck.exe""#);
        assert_eq!((RUN_KEY, RUN_VALUE_NAME), (r"Software\Microsoft\Windows\CurrentVersion\Run", "CraftDeck"));
    }

    #[test]
    fn the_mac_version_comes_from_info_plist() {
        let xml = "<dict>\n  <key>CFBundleName</key><string>FrameDeck</string>\n  <key>CFBundleShortVersionString</key>\n  <string>1.2</string>\n</dict>";
        assert_eq!(plist_string(xml, "CFBundleShortVersionString").as_deref(), Some("1.2"));
        assert_eq!(plist_string(xml, "CFBundleName").as_deref(), Some("FrameDeck"));
        assert_eq!(plist_string(xml, "CFBundleVersion"), None);
        assert_eq!(plist_string("<key>CFBundleName</key><true/>", "CFBundleName"), None);
    }

    #[test]
    fn versions_drop_a_last_zero() {
        assert_eq!(version_text([0, 21, 1, 0]), "0.21.1");
        assert_eq!(version_text([1, 2, 0, 7]), "1.2.0.7");
    }
}
