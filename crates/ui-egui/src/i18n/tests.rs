//! The catalog checks: every key the code looks up is in the English catalog, no catalog has keys
//! the code doesn't use, and placeholders match English. A missing translation reads English and
//! fails nothing: [`missing_translations_report`] lists them (`cargo xtask i18n-report`).

use std::collections::BTreeSet;

use super::{Forms, LANGS, Lang, Plural, Text, chain, fill, find, plural, resolve};

/// Keys looked up from data rather than written as `tr("…")` in the code: the main menu's
/// submenu names (the engine's menu catalog) and labels of engine and document enums.
fn dynamic_keys() -> BTreeSet<String> {
    let mut keys: BTreeSet<String> = lumen_engine::catalog::MENU.iter().flat_map(|m| m.menu.split('/')).map(str::to_string).collect();
    keys.extend(dynamic_labels().into_iter().map(str::to_string));
    keys
}

/// Labels from engine and document data the UI shows through `tr(x.label())` and isn't written as
/// a literal anywhere in the UI: node kinds (and the Design panel header's plurals), blend modes,
/// stroke caps and width profiles, effects, brushes, image filters, frame preset categories, Dev Mode
/// properties, comment filters and sorts, change kinds, the live status.
// shortcut: a hand-kept list; enumerate each enum's `ALL` here when a label goes missing in review.
const DATA_LABELS: &[&str] = &[
    "Added",
    "Align",
    "All comments",
    "Alpha",
    "Angle",
    "Background blur",
    "Black & white",
    "Blend",
    "Bristle",
    "Circle",
    "Color burn",
    "Color dodge",
    "Component",
    "Component set",
    "Component sets",
    "Confetti",
    "Content",
    "Cool",
    "Darken",
    "Desktop",
    "Difference",
    "Direction",
    "Distance",
    "Dots",
    "Drop shadow",
    "Duo",
    "Ellipses",
    "Exclude",
    "Excludes",
    "Exclusion",
    "Eye",
    "Fade",
    "Fills",
    "Frames",
    "Glass",
    "Group",
    "Groups",
    "Hard light",
    "Hue",
    "Ink",
    "Inner shadow",
    "Instances",
    "Intersect",
    "Intersects",
    "Joining…",
    "Layer blur",
    "Leaves",
    "Lighten",
    "Line arrow",
    "Lines",
    "Luminance",
    "Luminosity",
    "Mono",
    "Multi",
    "Multiply",
    "Muted",
    "No status",
    "Noise",
    "Normal",
    "Only your threads",
    "Padding",
    "Paper",
    "Pass through",
    "Phone",
    "Pinch",
    "Plus darker",
    "Plus lighter",
    "Polygons",
    "Presentation",
    "Progressive",
    "Rectangles",
    "Removed",
    "Reversed triangle",
    "Ribbon",
    "Rounded",
    "Screen",
    "Sections",
    "Slices",
    "Social media",
    "Soft light",
    "Sort by date",
    "Sort by page",
    "Square",
    "Stars",
    "Strokes",
    "Style",
    "Subtract",
    "Subtracts",
    "Tablet",
    "Taper",
    "Taper both ends",
    "Text align",
    "Texts",
    "Texture",
    "Triangle arrow",
    "Uniform",
    "Union",
    "Unions",
    "Unread",
    "Vectors",
    "Vivid",
    "Warm",
    "Watch",
    "Wedge",
    "Weight",
];

/// Labels of engine enums the UI shows through `tr(x.label())`, read from the engine, plus [`DATA_LABELS`].
fn dynamic_labels() -> Vec<&'static str> {
    use lumen_engine::keymap::{GESTURES, Group};
    let mut v: Vec<&'static str> = lumen_engine::ToolId::ALL.iter().map(|t| t.label()).collect();
    v.extend(lumen_engine::vectoredit::VTool::ALL.iter().map(|t| t.label()));
    // Board shapes, stamps and code languages (the board tools' flyouts and the contextual bar).
    v.extend(lumen_doc::BoardShape::ALL.iter().map(|b| b.label()));
    v.extend(lumen_doc::Stamp::ALL.iter().map(|b| b.label()));
    v.extend(lumen_doc::TapePattern::ALL.iter().chain([&lumen_doc::TapePattern::Image]).map(|t| t.label()));
    v.extend(lumen_doc::CodeLanguage::ALL.iter().map(|l| l.label()));
    v.extend(lumen_engine::board::MindSides::ALL.iter().map(|m| m.label()));
    v.extend(lumen_engine::board_templates::TEMPLATES.iter().map(|t| t.name));
    v.extend(Group::ALL.iter().map(|g| g.label()));
    v.extend(GESTURES.iter().flat_map(|(_, label, mac, other)| [*label, *mac, *other]));
    v.extend(DATA_LABELS);
    v.push(lumen_engine::live::TOO_LARGE_TO_JOIN);
    // The starter templates' names, descriptions and kinds.
    v.extend(lumen_engine::templates::TEMPLATES.iter().flat_map(|t| [t.name, t.description, t.kind.label()]));
    v
}

/// Ids of main-menu items whose label isn't the command's (besides a closing "…").
fn menu_worded_differently() -> BTreeSet<&'static str> {
    let bare = |s: &'static str| s.trim_end_matches('…');
    lumen_engine::catalog::MENU
        .iter()
        .filter(|m| lumen_engine::find_command(m.id).is_some_and(|c| bare(c.label) != bare(m.label)))
        .map(|m| m.id)
        .collect()
}

/// The string literals passed to `tr`, `trf`, `trn` and `tr_noop` in this crate's sources.
fn used_keys() -> BTreeSet<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut keys = BTreeSet::new();
    for path in sources(&dir) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.ends_with("_tests.rs") || name == "i18n.rs" {
            continue;
        }
        keys.extend(literals(&std::fs::read_to_string(&path).unwrap(), LOOKUPS));
    }
    keys
}

/// Every `.rs` file under `dir`, in subdirectories too, leaving out test code: `tests.rs` and
/// anything under a `tests` directory.
fn sources(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                out.extend(sources(&path));
            }
        } else if name.ends_with(".rs") && name != "tests.rs" {
            out.push(path);
        }
    }
    out
}

/// The importers' fixed notes: the string literals passed to `warn` in the `.fig` and REST import
/// sources. The import report shows a note translated when the catalog has it, so each one is a key
/// `en.toml` (and every complete language) must have, and an entry for a note the importers no
/// longer give shows up as unused.
fn importer_notes() -> BTreeSet<String> {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../format/src");
    let mut keys = BTreeSet::new();
    for dir in ["fig", "rest"] {
        // The module root sits beside its directory (`fig.rs` + `fig/`) or inside it (`fig/mod.rs`).
        let root = src.join(format!("{dir}.rs"));
        for path in sources(&src.join(dir)).into_iter().chain(root.exists().then_some(root)) {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            // export.rs and export/ warn about what a `.fig` export leaves out, not about an import.
            if name.contains("tests") || name == "export.rs" || path.starts_with(src.join("fig/export")) {
                continue;
            }
            keys.extend(literals(&std::fs::read_to_string(&path).unwrap(), &["warn("]));
        }
    }
    // The `.fig` mapping itself is craft-fig's (`craft_fig::rest`); its notes are ours to translate.
    let rest = craft_fig_src().join("rest");
    for path in sources(&rest).into_iter().chain([rest.with_extension("rs")]) {
        if !path.file_name().unwrap().to_string_lossy().contains("tests") {
            keys.extend(literals(&std::fs::read_to_string(&path).unwrap(), &["warn("]));
        }
    }
    keys
}

/// The `src` directory of the craft-fig sources this build uses, as Cargo resolved them.
fn craft_fig_src() -> std::path::PathBuf {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    // Unfiltered, `cargo metadata` needs every target's packages (accesskit_ios, ...) in Cargo's
    // cache, and `--offline` cannot fetch them; a build fetches only the host's. Filter to the host.
    let version = std::process::Command::new(&cargo).arg("-vV").output().unwrap();
    let version = String::from_utf8(version.stdout).unwrap();
    let host = version.lines().find_map(|l| l.strip_prefix("host: ")).expect("cargo -vV names its host");
    let out = std::process::Command::new(&cargo)
        .args(["metadata", "--format-version", "1", "--offline", "--filter-platform", host])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(out.status.success(), "cargo metadata: {}", String::from_utf8_lossy(&out.stderr));
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let package = meta["packages"].as_array().unwrap().iter().find(|p| p["name"] == "craft-fig").expect("craft-fig is a dependency");
    std::path::Path::new(package["manifest_path"].as_str().unwrap()).parent().unwrap().join("src")
}

/// The lookup functions whose first argument is a catalog key.
const LOOKUPS: &[&str] = &["tr(", "trf(", "trn(", "tr_noop("];

/// The first-argument string literals of the functions `fns` (each with its `(`) in `src`.
fn literals(src: &str, fns: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for f in fns {
        let mut from = 0;
        while let Some(i) = src.get(from..).and_then(|s| s.find(f)) {
            let at = from + i;
            from = at + f.len();
            let prev = src.get(..at).and_then(|s| s.chars().next_back());
            if prev.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let rest = src.get(from..).unwrap().trim_start();
            if let Some(lit) = rest.strip_prefix('"').and_then(string_literal) {
                out.push(lit);
            }
        }
    }
    out
}

/// A Rust string literal's value (after its opening quote), up to the closing quote.
fn string_literal(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                '\n' => {
                    while chars.peek().is_some_and(|c| c.is_whitespace()) {
                        chars.next();
                    }
                }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    None
}

fn placeholders(s: &str) -> BTreeSet<&str> {
    s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|(name, _)| name)).collect()
}

fn forms(t: &Text) -> Vec<&'static str> {
    match t {
        Text::Plain(s) => vec![s],
        Text::Plural(Forms { one, few, many, other }) => one.iter().chain(few).chain(many).copied().chain([*other]).collect(),
    }
}

/// The browser build bakes in every catalog: a row is a key and a two-word entry, not an entry
/// with room for four strings.
#[test]
fn a_catalog_row_is_four_words() {
    assert_eq!(std::mem::size_of::<Text>(), 2 * std::mem::size_of::<usize>());
    assert_eq!(std::mem::size_of::<(&str, Text)>(), 4 * std::mem::size_of::<usize>());
}

fn english() -> &'static Lang {
    LANGS.first().filter(|l| l.code == "en").expect("locales/en.toml is baked in first")
}

#[test]
fn every_key_in_the_code_is_in_the_english_catalog_and_no_other() {
    let used: BTreeSet<String> = used_keys().into_iter().chain(dynamic_keys()).chain(importer_notes()).collect();
    let en: BTreeSet<String> = english().ui().iter().map(|(k, _)| k.to_string()).collect();
    let missing: Vec<_> = used.difference(&en).collect();
    let unused: Vec<_> = en.difference(&used).collect();
    assert!(
        missing.is_empty(),
        "keys missing from locales/en.toml:\n{}",
        missing.iter().map(|k| format!("{k:?} = {k:?}")).collect::<Vec<_>>().join("\n")
    );
    assert!(unused.is_empty(), "keys in locales/en.toml the code doesn't use: {unused:?}");
}

#[test]
fn english_text_is_its_key_except_plurals() {
    for (k, t) in english().ui() {
        if let Text::Plain(s) = t {
            // "Fill|sizing": the same English as "Fill", translated apart (a context after `|`).
            assert_eq!(k.split('|').next(), Some(*s), "an English entry differs from its key (the key is the English text)");
        }
    }
    assert!(english().commands().is_empty() && english().menu().is_empty(), "English command labels come from the engine");
}

/// The ids `[commands]` entries translate: every command and every main-menu item.
fn command_ids() -> BTreeSet<&'static str> {
    lumen_engine::all_commands()
        .iter()
        .map(|c| c.id)
        .chain(lumen_engine::catalog::MENU.iter().map(|m| m.id).filter(|id| !id.is_empty()))
        .collect()
}

#[test]
fn catalogs_have_known_keys_and_matching_placeholders() {
    let en = english();
    let ids = command_ids();
    for lang in LANGS {
        assert!(!lang.name.is_empty(), "{}: [meta] name is missing", lang.code);
        for (k, t) in lang.ui() {
            let src = find(en.ui(), k).unwrap_or_else(|| panic!("{}: unknown key {k:?}", lang.code));
            let want = placeholders(forms(src).last().unwrap());
            for (i, form) in forms(t).iter().enumerate() {
                let got = placeholders(form);
                // A "one" form may spell the count out ("una capa").
                let ok = if matches!(t, Text::Plural(Forms { one: Some(_), .. })) && i == 0 { got.is_subset(&want) } else { got == want };
                assert!(ok, "{}: {k:?} has placeholders {got:?}, English has {want:?}", lang.code);
            }
            assert_eq!(matches!(t, Text::Plural(_)), matches!(src, Text::Plural(_)), "{}: {k:?} plural or not as in English", lang.code);
        }
        for (id, t) in lang.commands().iter().chain(lang.menu()) {
            assert!(ids.contains(id), "{}: unknown command id {id:?}", lang.code);
            assert!(matches!(t, Text::Plain(s) if !s.trim().is_empty()), "{}: {id:?} is empty or plural", lang.code);
        }
        for (id, _) in lang.menu() {
            assert!(menu_worded_differently().contains(id), "{}: [menu] {id:?} reads like the command; [commands] covers it", lang.code);
        }
    }
}

/// What each language lacks: UI strings, command labels and menu wordings that read as in English
/// because neither its catalog nor the one it overlays has them. It prints them and always passes.
#[test]
fn missing_translations_report() {
    let ids = command_ids();
    let worded = menu_worded_differently();
    for (i, lang) in LANGS.iter().enumerate().filter(|(_, l)| l.code != "en") {
        let own = || chain(i).filter(|l| l.code != "en");
        let ui: Vec<_> = english().ui().iter().map(|(k, _)| *k).filter(|k| own().all(|l| find(l.ui(), k).is_none())).collect();
        let commands: Vec<_> = ids.iter().filter(|id| own().all(|l| find(l.commands(), id).is_none())).collect();
        let menu: Vec<_> = worded.iter().filter(|id| own().all(|l| find(l.menu(), id).is_none())).collect();
        println!("{}: {} UI strings, {} command labels, {} menu wordings missing", lang.code, ui.len(), commands.len(), menu.len());
        for k in ui {
            println!("  {k:?}");
        }
        for id in commands {
            println!("  [commands] {id}");
        }
        for id in menu {
            println!("  [menu] {id}");
        }
    }
}

#[test]
fn a_live_failure_the_ui_knows_is_read_back_for_translation() {
    use lumen_engine::live::TOO_LARGE_TO_JOIN;
    let reason = TOO_LARGE_TO_JOIN.replace("{mb}", "1024");
    assert!(matches!(crate::live::failure_text(&reason), std::borrow::Cow::Owned(t) if t == reason));
    assert!(matches!(crate::live::failure_text("Couldn't reach the server"), std::borrow::Cow::Borrowed(_)));
}

#[test]
fn the_key_scanner_reads_rust_literals() {
    let src = r#"x(tr("A \"b\"")); trf(
        "C {n}", &[]); attr("no"); tr_noop("D\
          E"); tr(label);"#;
    assert_eq!(literals(src, LOOKUPS), vec!["A \"b\"", "C {n}", "DE"]);
    assert_eq!(literals(r#"self.warn("a note"); s.warn(format!("{n}")); forewarn("no")"#, &["warn("]), vec!["a note"]);
}

#[test]
fn czech_integer_plurals() {
    assert_eq!(plural("cs", 1), Plural::One);
    for n in [2, 3, 4] {
        assert_eq!(plural("cs", n), Plural::Few, "{n}");
    }
    for n in [0, 5, 11, 12, 21, 22, 100, 1_000_000] {
        assert_eq!(plural("cs", n), Plural::Other, "{n}");
    }
}

#[test]
fn polish_integer_plurals() {
    assert_eq!(plural("pl", 1), Plural::One);
    for n in [2, 3, 4, 22, 23, 24, 102, 104, 1_002] {
        assert_eq!(plural("pl", n), Plural::Few, "{n}");
    }
    for n in [0, 5, 10, 11, 12, 13, 14, 19, 20, 21, 25, 31, 100, 101, 111, 112, 114, 1_000_000] {
        assert_eq!(plural("pl", n), Plural::Many, "{n}");
    }
}

#[test]
fn the_language_preference_takes_language_codes() {
    let mut s = lumen_engine::Session::new();
    assert_eq!(s.prefs.language, "system");
    s.execute("pref.language", &serde_json::json!({"language": "es-419"})).unwrap();
    assert_eq!(s.prefs.language, "es-419");
    for bad in ["", "../es", "es--ES", "abcdefghi"] {
        assert!(s.execute("pref.language", &serde_json::json!({"language": bad})).is_err(), "{bad:?}");
    }
}

/// A damaged packed catalog reads as no catalog (the UI shows English), never as partial or
/// misparsed rows.
#[test]
fn damaged_packed_catalogs_are_refused() {
    let lang = &LANGS[LANGS.iter().position(|l| l.code == "en").unwrap()];
    assert!(super::unpack(lang.packed, lang.unpacked_len).is_some_and(|t| t.ui.len() == lang.ui().len()));
    assert!(super::unpack(&lang.packed[..lang.packed.len() / 2], lang.unpacked_len).is_none(), "truncated stream");
    assert!(super::unpack(lang.packed, lang.unpacked_len + 1).is_none(), "declared size too large");
    assert!(super::unpack(lang.packed, lang.unpacked_len - 1).is_none(), "declared size too small");
}

/// The app is in English only: whatever the computer's language or an older preference says.
#[test]
fn every_preference_shows_english() {
    assert_eq!(LANGS.len(), 1);
    for (pref, system) in [("system", Some("fr-CA")), ("ar", None), ("zh-Hant", None), ("", None)] {
        assert_eq!(LANGS[resolve(pref, system)].code, "en", "{pref} {system:?}");
    }
    assert_eq!(fill("{a} and {b}", &[("a", &1), ("b", &"{a}")]), "1 and {a}");
}
