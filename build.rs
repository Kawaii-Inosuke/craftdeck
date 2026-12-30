//! Windows only: puts the CraftDeck icon and version details into `craftdeck.exe`, so Explorer,
//! the taskbar and Alt-Tab show them. A missing resource compiler is only a warning.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/craftdeck.ico");
    println!("cargo:rerun-if-env-changed=CRAFTDECK_RELEASE");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/craftdeck.ico")
            .set("ProductName", "CraftDeck")
            .set("FileDescription", "CraftDeck")
            .set("CompanyName", "91Ninjas")
            .set("OriginalFilename", "craftdeck.exe")
            .set("InternalName", "craftdeck");
        // A release says its version (`CRAFTDECK_RELEASE`, set on tag builds) in the file's details too.
        if let Ok(v) = std::env::var("CRAFTDECK_RELEASE") {
            let v = v.trim().trim_start_matches(['v', 'V']);
            if !v.is_empty() {
                res.set("ProductVersion", v).set("FileVersion", v);
            }
        }
        if let Err(e) = res.compile() {
            println!("cargo:warning=craftdeck.exe built without its icon: {e}");
        }
    }
}
