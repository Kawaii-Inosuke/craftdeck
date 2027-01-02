//! Windows only: embed the app icon and version info (VERSIONINFO) into `motionkit.exe`.
//!
//! On every other target this does nothing beyond recording the built channel/version the app
//! reports. A missing resource compiler is a warning, so a cross-compile from macOS or Linux still
//! links, unless `MOTIONKIT_REQUIRE_WINRES=1` (set by the release and nightly workflows) turns it
//! into an error.

#[path = "src/build_channel.rs"]
mod build_channel;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=MOTIONKIT_BUILD_CHANNEL");
    println!("cargo:rustc-check-cfg=cfg(motionkit_nightly_v1)");
    // `MOTIONKIT_BUILD_CHANNEL=nightly-v1` compiles the isolated Nightly flavor; unset, empty or
    // `stable` compiles stable. Anything else is a build error rather than a silent fallback.
    let nightly = match std::env::var("MOTIONKIT_BUILD_CHANNEL").as_deref() {
        Ok("nightly-v1") => {
            println!("cargo:rustc-cfg=motionkit_nightly_v1");
            true
        }
        Ok("stable" | "") | Err(std::env::VarError::NotPresent) => false,
        _ => {
            eprintln!("unsupported MOTIONKIT_BUILD_CHANNEL (expected stable or nightly-v1)");
            std::process::exit(1);
        }
    };
    println!("cargo:rerun-if-changed=../../assets/app-icon/motionkit.ico");
    println!("cargo:rerun-if-changed=../../assets/app-icon/motionkit-nightly.ico");
    println!("cargo:rerun-if-env-changed=MOTIONKIT_REQUIRE_WINRES");
    println!("cargo:rerun-if-env-changed=MOTIONKIT_VERSION");
    println!("cargo:rerun-if-env-changed=MOTIONKIT_OVERRIDE_VERSION");
    println!("cargo:rerun-if-env-changed=MOTIONKIT_BUILD_SHA");
    println!("cargo:rerun-if-env-changed=MOTIONKIT_BUILD_DATE");
    println!("cargo:rerun-if-env-changed=CRAFTDECK_RELEASE");
    // A nightly build refuses a version the feed would not have produced: the same identity the
    // Linux, macOS and Windows packaging checks require. Stable keeps its Cargo version.
    let cargo_version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let built_version = if nightly {
        // `MOTIONKIT_VERSION` is the feed identity the shared workflow passes;
        // `MOTIONKIT_OVERRIDE_VERSION` is what this repo's own Linux packaging scripts pass. Accept
        // either, or a nightly built by package.sh would print the Cargo version and fail the
        // version check in nightly-common.sh.
        let version = match std::env::var("MOTIONKIT_VERSION").or_else(|_| std::env::var("MOTIONKIT_OVERRIDE_VERSION")) {
            Ok(version) if build_channel::is_nightly_version(&version) => version,
            _ => {
                eprintln!("nightly-v1 requires an explicit MOTIONKIT_VERSION (or MOTIONKIT_OVERRIDE_VERSION) feed identity");
                std::process::exit(1);
            }
        };
        match (std::env::var("MOTIONKIT_BUILD_SHA"), std::env::var("MOTIONKIT_BUILD_DATE")) {
            (Ok(sha), Ok(date)) if build_channel::identity_matches(&version, &sha, &date) => version,
            _ => {
                eprintln!("nightly-v1 requires a matching MOTIONKIT_BUILD_SHA (40 hex) and MOTIONKIT_BUILD_DATE");
                std::process::exit(1);
            }
        }
    } else {
        // A CraftDeck release build carries the one release version all four apps show.
        std::env::var("CRAFTDECK_RELEASE").ok().filter(|v| !v.trim().is_empty()).unwrap_or(cargo_version)
    };
    println!("cargo:rustc-env=MOTIONKIT_BUILT_VERSION={built_version}");
    let commit =
        std::env::var("MOTIONKIT_BUILD_SHA").ok().filter(|sha| sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    println!("cargo:rustc-env=MOTIONKIT_BUILT_COMMIT={}", commit.as_deref().unwrap_or(""));

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(build_channel::windows_icon_path(nightly))
        .set("ProductName", if nightly { "MotionDeck Nightly" } else { "MotionDeck" })
        .set("FileDescription", if nightly { "MotionDeck Nightly" } else { "MotionDeck" })
        .set("CompanyName", "91Ninjas")
        .set("LegalCopyright", "Copyright (c) 2026 The MotionDeck contributors. MIT OR Apache-2.0.")
        .set("OriginalFilename", "motionkit.exe")
        .set("InternalName", "motionkit");
    if nightly {
        // The Launcher checks the PE ProductVersion against the exact feed identity, not FileVersion.
        res.set("ProductVersion", &built_version);
    }
    if let Err(e) = res.compile() {
        if std::env::var_os("MOTIONKIT_REQUIRE_WINRES").is_some() {
            panic!("embedding Windows resources failed: {e}");
        }
        println!("cargo:warning=motionkit.exe built without icon/version resources: {e}");
    }
}
