//! Optional dojo-fonts build input (see dojo/dojo-fonts `docs/integration.md`).
//!
//! With `DOJO_FONTS_DIR=<absolute path of a dojo-fonts checkout>` (a relative path resolves from
//! the workspace root) this embeds every font listed in its `fonts/manifest.txt` as
//! [`DOJO_FONTS`](crate::fonts::DOJO_FONTS); unset, `DOJO_FONTS` is empty and nothing else
//! changes. A `DOJO_FONTS_DIR` that is not a checkout is a warning, or an error with
//! `DOJO_FONTS_REQUIRED=1` (release builds), which also makes an unset or empty
//! `DOJO_FONTS_DIR` an error.
//!
//! Native builds embed every font. The web (wasm32) build embeds only the UI font (BIZ UDPGothic
//! Regular, ~4.5 MB) in [`DOJO_FONTS`](crate::fonts::DOJO_FONTS) and emits
//! [`SERVED_FONTS`](crate::fonts::SERVED_FONTS) via `dojo_fonts_build::Embed::serve` under
//! `fonts/ui/` for Devanagari, any other Indic faces in `dojo-fonts`, and the other small
//! script fallbacks so the browser fetches them on demand instead of bloating the `.wasm`.
//! [`DOJO_WASM_FACES`](crate::fonts::DOJO_WASM_FACES) lists the embedded web faces on every
//! target, and [`DOJO_WASM_SERVED_FACES`](crate::fonts::DOJO_WASM_SERVED_FACES) lists the
//! served web faces on every target. Only the local directory is read: no network.

use std::fmt::Write as _;
use std::path::PathBuf;

use dojo_fonts_build::Embed;

#[path = "build/served_faces.rs"]
mod served_faces;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build/served_faces.rs");
    println!("cargo::rerun-if-env-changed=DOJO_FONTS_DIR");
    println!("cargo::rerun-if-env-changed=DOJO_FONTS_REQUIRED");
    let required = std::env::var_os("DOJO_FONTS_REQUIRED").is_some_and(|v| v == "1");
    let dir = std::env::var_os("DOJO_FONTS_DIR").filter(|d| !d.is_empty()).map(|d| from_workspace(PathBuf::from(d)));
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    let mut src = String::from("pub static DOJO_FONTS: &[DojoFont] = &[\n");
    let mut wasm_faces = String::new();
    let mut wasm_served_faces = String::new();
    match &dir {
        Some(dir) => match dojo_fonts(dir) {
            Ok((entries, faces, served)) => {
                src.push_str(&entries);
                wasm_faces = faces;
                wasm_served_faces = served;
            }
            Err(e) if required => println!("cargo::error=DOJO_FONTS_DIR={}: {e}", dir.display()),
            Err(e) => println!("cargo::warning=building without dojo-fonts: DOJO_FONTS_DIR={}: {e}", dir.display()),
        },
        None if required => {
            println!("cargo::error=DOJO_FONTS_REQUIRED=1 but DOJO_FONTS_DIR is unset or empty: point it at a dojo-fonts checkout (absolute path)");
        }
        None => {}
    }
    src.push_str("];\n");
    src.push_str("/// The (family, style) faces of [`DOJO_FONTS`] the web (wasm32) build embeds; every target lists them.\n");
    src.push_str(&format!("pub static DOJO_WASM_FACES: &[(&str, &str)] = &[\n{wasm_faces}];\n"));
    src.push_str("/// The (family, style) faces the web (wasm32) build serves on demand under `fonts/ui/`; every target lists them.\n");
    src.push_str(&format!("pub static DOJO_WASM_SERVED_FACES: &[(&str, &str)] = &[\n{wasm_served_faces}];\n"));
    let out = out_dir.join("dojo_fonts.rs");
    if let Err(e) = std::fs::write(&out, src) {
        println!("cargo::error=writing {}: {e}", out.display());
    }
    if dojo_fonts_build::target_is_wasm() {
        let embed = Embed::new().required(required);
        let embed = match &dir {
            Some(dir) => embed.dir(dir),
            None => embed,
        };
        let served = embed
            .filter(|f| {
                let scripts: Vec<&str> = f.scripts.iter().map(String::as_str).collect();
                served_faces::is_served_face(&f.family, &f.style, &scripts)
            })
            .serve(out_dir.join("served"), served_faces::SERVED_URL)
            .write("dojo_fonts_served.rs");
        if let Err(e) = served {
            println!("cargo::error={e}");
        }
    }
}

/// Resolve a relative `DOJO_FONTS_DIR` from the workspace root rather than `crates/text`.
fn from_workspace(dir: PathBuf) -> PathBuf {
    if dir.is_absolute() {
        return dir;
    }
    let crate_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    crate_dir.join("../..").join(dir)
}

/// The face the web build embeds directly in the `.wasm` binary.
fn wasm_keeps(family: &str, style: &str) -> bool {
    style == "Regular" && family == "BIZ UDPGothic"
}

/// One `DojoFont { .. }` initialiser per manifest line, and the `(family, style)` pairs the web
/// build embeds vs. serves on demand.
fn dojo_fonts(dir: &std::path::Path) -> Result<(String, String, String), String> {
    let manifest = dir.join("fonts/manifest.txt");
    println!("cargo::rerun-if-changed={}", manifest.display());
    let text = std::fs::read_to_string(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let wasm = dojo_fonts_build::target_is_wasm();
    let mut out = String::new();
    let mut faces = String::new();
    let mut served = String::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let f: Vec<&str> = line.split(" | ").map(str::trim).collect();
        let [family, style, file, scripts, ..] = f.as_slice() else {
            return Err(format!("malformed manifest line: {line}"));
        };
        let raw_scripts: Vec<&str> = scripts.split(',').map(str::trim).collect();
        let keep = wasm_keeps(family, style);
        let is_served = served_faces::is_served_face(family, style, &raw_scripts);
        if is_served {
            let _ = writeln!(served, "    ({family:?}, {style:?}),");
        }
        if wasm && !keep {
            continue;
        }
        let path = dir.join(file).canonicalize().map_err(|e| format!("{file}: {e}"))?;
        println!("cargo::rerun-if-changed={}", path.display());
        let scripts: Vec<String> = raw_scripts.iter().map(|s| format!("{s:?}")).collect();
        let _ = writeln!(
            out,
            "    DojoFont {{ family: {family:?}, style: {style:?}, scripts: &[{}], bytes: include_bytes!({:?}) }},",
            scripts.join(", "),
            path.display().to_string(),
        );
        if keep {
            let _ = writeln!(faces, "    ({family:?}, {style:?}),");
        }
    }
    Ok((out, faces, served))
}
