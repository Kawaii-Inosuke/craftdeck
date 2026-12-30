//! What CraftDeck asks of the operating system: one copy at a time, starting with Windows, and
//! reading an app's version. Elsewhere these are no-ops for now (Windows comes first).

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

    pub fn file_version(_exe: &Path) -> Option<String> {
        None
    }

    pub fn trim_memory() {}
}

pub use imp::{file_version, first_instance, trim_memory};

/// Adds or removes the value that starts CraftDeck with Windows. In the testing sandbox
/// ([`crate::paths::sandbox`]) nothing is written.
pub fn set_start_with_windows(on: bool, exe: &Path) -> Result<(), String> {
    if crate::paths::sandbox().is_some() {
        return Ok(());
    }
    imp::set_start_with_windows(on, exe)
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
    fn versions_drop_a_last_zero() {
        assert_eq!(version_text([0, 21, 1, 0]), "0.21.1");
        assert_eq!(version_text([1, 2, 0, 7]), "1.2.0.7");
    }
}
