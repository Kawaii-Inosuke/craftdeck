use std::sync::{Mutex, MutexGuard, PoisonError};

use dojo_video91::i18n::Lang;
use dojo_video91::menu::{MenuBar, Node};

use super::*;

/// The interface language is one value for the process: the trials that switch it, or that read
/// labels in English, take turns.
static SERIAL: Mutex<()> = Mutex::new(());

/// Holds the language for one trial, back in English when it ends.
pub(crate) struct English {
    _turn: MutexGuard<'static, ()>,
}

impl English {
    pub(crate) fn hold() -> English {
        let turn = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        set_lang(&egui::Context::default(), Lang::EN);
        English { _turn: turn }
    }
}

impl Drop for English {
    fn drop(&mut self) {
        set_lang(&egui::Context::default(), Lang::EN);
    }
}

/// `tl!` and `tlf!` take plain string literals: the catalog scan (`tl_literals`) reads no other kind.
#[test]
fn tl_literals_are_plain_strings() {
    for (path, text) in sources() {
        assert!(!text.contains("tl!(r") && !text.contains("tlf!(r"), "{path}: use a plain string literal in tl! and tlf!");
    }
}

/// The menu bar's titles, submenu titles, headings and item labels, depth first.
fn menu_labels(bar: &MenuBar) -> Vec<String> {
    fn walk(nodes: &[Node], out: &mut Vec<String>) {
        for node in nodes {
            match node {
                Node::Item(item) => out.push(item.label.clone()),
                Node::Submenu { label, children, .. } => {
                    out.push(label.clone());
                    walk(children, out);
                }
                Node::Heading(label) => out.push(label.clone()),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for menu in &bar.menus {
        out.push(menu.title.clone());
        walk(&menu.children, &mut out);
    }
    out
}

/// Every string the interface translates: the menu bar's labels (built in English), `tl!`/`tlf!`
/// literals, and names translated through `I18N.t`. Call it holding [`English`].
fn interface_strings() -> Vec<String> {
    let app = crate::VideoApp::new(videokit_engine::Session::default(), &egui::Context::default());
    let mut out = Vec::new();
    for label in menu_labels(&crate::menu_model::build(&app)) {
        push(&mut out, &label);
    }
    for (_, text) in sources() {
        tl_literals(&text).iter().for_each(|lit| push(&mut out, lit));
    }
    dynamic_names().iter().for_each(|n| push(&mut out, n));
    out
}

/// The crate's sources (`src/**/*.rs`), each cut at its test module.
fn sources() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
    while let Some(d) = dirs.pop() {
        for entry in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = entry.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|e| e == "rs") && p.file_name().is_some_and(|n| n != "tests.rs") {
                // a Windows checkout with core.autocrlf has CRLF, which the `\n` below would not match
                let text = std::fs::read_to_string(&p).unwrap_or_default().replace("\r\n", "\n");
                let cut = text.find("#[cfg(test)]\nmod tests").unwrap_or(text.len());
                out.push((p.display().to_string(), text[..cut].to_string()));
            }
        }
    }
    out
}

/// The (unescaped) string literals passed to `tl!` and `tlf!` in a source file.
fn tl_literals(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    loop {
        let next = ["tl!(", "tlf!("].into_iter().filter_map(|p| Some((rest.find(p)?, p.len()))).min();
        let Some((at, len)) = next else { break };
        rest = &rest[at + len..];
        let Some(after_quote) = rest.trim_start().strip_prefix('"') else { continue };
        rest = after_quote;
        let mut lit = String::new();
        let mut chars = rest.char_indices();
        let mut end = rest.len();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => {
                    end = i + 1;
                    break;
                }
                '\\' => match chars.next().map(|(_, e)| e) {
                    Some('n') => lit.push('\n'),
                    Some('t') => lit.push('\t'),
                    Some('u') => {
                        // \u{201c}
                        let hex: String = chars.by_ref().map(|(_, h)| h).take_while(|h| *h != '}').filter(|h| *h != '{').collect();
                        lit.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                    }
                    Some(e) => lit.push(e),
                    None => {}
                },
                c => lit.push(c),
            }
        }
        rest = &rest[end..];
        out.push(lit);
    }
    out
}

/// Does `s` hold words to translate? Numbers with units ("1.25 kHz", "24 fps", "8 Bit", "100 IRE")
/// and the language names (always shown in their own language) don't.
fn translatable(s: &str) -> bool {
    const UNITS: [&str; 14] = ["Hz", "kHz", "dB", "oct", "fps", "IRE", "mm", "px", "ms", "s", "x", "Bit", "HLG", "PQ"];
    !LANGUAGES.iter().any(|(_, name)| *name == s) && s.split(|c: char| !c.is_alphabetic()).any(|w| !w.is_empty() && !UNITS.contains(&w))
}

fn push(out: &mut Vec<String>, s: &str) {
    if translatable(s) && !out.iter().any(|o| o == s) {
        out.push(s.to_string());
    }
}

fn settings_rows(list: &[videokit_engine::settings::Row], out: &mut Vec<String>) {
    use videokit_engine::settings::{Kind, Row};
    for r in list {
        match r {
            Row::Field(f) => {
                push(out, f.label);
                match f.kind {
                    Kind::Int { unit, .. } | Kind::Float { unit, .. } => push(out, unit),
                    Kind::Choice(opts) => opts.iter().for_each(|(_, l)| push(out, l)),
                    _ => {}
                }
            }
            Row::Group(title, inner) => {
                push(out, title);
                settings_rows(inner, out);
            }
            Row::Note(text) => push(out, text),
            Row::Button { label, .. } => push(out, label),
            Row::Custom(_) => {}
        }
    }
}

/// Names the interface shows through `I18N.t` rather than as `tl!` literals: registries and
/// schemas from the engine and the other crates, and the UI's own enums.
fn dynamic_names() -> Vec<String> {
    let mut out = Vec::new();
    for c in videokit_engine::settings::categories() {
        push(&mut out, c.title);
        settings_rows(c.rows, &mut out);
    }
    videokit_engine::settings::DURATION_UNITS.iter().for_each(|(_, l)| push(&mut out, l));
    for top in videokit_project::vtransition::EFFECT_TOP_FOLDERS {
        push(&mut out, videokit_project::vtransition::effect_folder_label(top));
    }
    for d in videokit_project::effect_defs() {
        push(&mut out, d.name);
        d.category.iter().for_each(|c| push(&mut out, c));
        for p in &d.params {
            push(&mut out, p.label);
            p.group.iter().for_each(|g| push(&mut out, g));
            if let videokit_project::ParamKind::Choice(opts) = p.kind {
                opts.iter().for_each(|o| push(&mut out, o));
            }
        }
    }
    crate::panels::timeline::CLIP_MENU.iter().flat_map(|g| g.iter()).for_each(|(l, _)| push(&mut out, l));
    crate::panels::timeline::EDIT_POINT_TYPES.iter().for_each(|(l, ..)| push(&mut out, l));
    crate::panels::project::NEW_ITEMS.iter().for_each(|(l, _)| push(&mut out, l));
    #[cfg(not(target_arch = "wasm32"))]
    crate::updates_ui::update_texts().into_iter().for_each(|t| push(&mut out, t));
    // section headers keyed by their English name (collapsed state), translated when drawn
    let sections = [
        // Color Grading
        "Basic Correction",
        "Creative",
        "Curves",
        "Color Wheels & Match",
        "HSL Secondary",
        "Vignette",
        // Properties
        "Transform",
        "Crop",
        // Essential Graphics
        "Layers",
        "Template Properties",
        "Responsive Design - Time",
        "Responsive Design - Position",
        "Align and Transform",
        "Text",
        "Shape",
        "Appearance",
    ];
    sections.iter().for_each(|s| push(&mut out, s));
    for p in videokit_render::lumetri_presets::presets() {
        push(&mut out, p.name);
        push(&mut out, p.folder);
        push(&mut out, p.description);
    }
    crate::dock::PanelKind::ALL.iter().for_each(|p| push(&mut out, p.title()));
    crate::dock::WORKSPACES.iter().for_each(|w| push(&mut out, w));
    videokit_project::Label::ALL.iter().for_each(|l| push(&mut out, l.name()));
    crate::panels::panel_state::SCOPE_PRESETS.iter().for_each(|p| push(&mut out, p.0));
    videokit_time::TimeDisplay::ALL.iter().for_each(|d| push(&mut out, d.label()));
    use videokit_engine::panels::Level;
    [Level::Info, Level::Warning, Level::Error].iter().for_each(|l| push(&mut out, l.label()));
    use videokit_scopes as sc;
    sc::ScopeKind::ALL.iter().for_each(|k| push(&mut out, k.label()));
    sc::WaveformType::ALL.iter().for_each(|k| push(&mut out, k.label()));
    sc::ParadeType::ALL.iter().for_each(|k| push(&mut out, k.label()));
    sc::ColorSpace::ALL.iter().for_each(|k| push(&mut out, k.label()));
    sc::Scale::ALL.iter().for_each(|k| push(&mut out, k.label()));
    sc::Brightness::ALL.iter().for_each(|k| push(&mut out, k.label()));
    [sc::Targets::Percent75, sc::Targets::Percent100].iter().for_each(|k| push(&mut out, k.label()));
    crate::state::PlaybackRes::ALL.iter().for_each(|r| push(&mut out, r.label()));
    crate::state::Tool::ALL.iter().for_each(|t| push(&mut out, t.label()));
    videokit_project::TimeInterpolation::ALL.iter().for_each(|m| push(&mut out, m.label()));
    videokit_project::CaptionFormat::ALL.iter().for_each(|f| push(&mut out, f.label()));
    videokit_project::MaskMode::ALL.iter().for_each(|m| push(&mut out, m.label()));
    use videokit_project::essential as es;
    for kind in es::AudioType::ALL {
        push(&mut out, kind.label());
        kind.sections().iter().for_each(|s| push(&mut out, s.label()));
    }
    es::EQ_PRESETS.iter().for_each(|p| push(&mut out, p.name));
    es::REVERB_PRESETS.iter().for_each(|p| push(&mut out, p.name));
    videokit_engine::essential_sound::presets(&videokit_engine::Session::default()).iter().for_each(|p| push(&mut out, &p.name));
    videokit_project::TrackMethod::ALL.iter().for_each(|m| push(&mut out, m.label()));
    videokit_project::AutomationMode::ALL.iter().for_each(|m| push(&mut out, m.label()));
    videokit_project::graphic_design::RollMode::ALL.iter().for_each(|m| push(&mut out, m.label()));
    videokit_project::InputMap::ALL.iter().for_each(|m| push(&mut out, m.label()));
    videokit_engine::panels::LOG_FIELDS.iter().for_each(|f| push(&mut out, f));
    videokit_engine::project_panel::BUILTIN_COLUMNS.iter().for_each(|c| push(&mut out, c));
    videokit_engine::project_panel::PROXY_WORDS.iter().for_each(|w| push(&mut out, w));
    videokit_project::find::COLUMNS.iter().for_each(|c| push(&mut out, c));
    videokit_project::FindOp::ALL.iter().for_each(|o| push(&mut out, o.label()));
    videokit_engine::media_browser::ALL_COLUMNS.iter().for_each(|c| push(&mut out, c));
    // export: presets, settings choices, ranges and pixel aspects
    use videokit_engine::export as ex;
    for p in ex::builtin_presets() {
        push(&mut out, &p.name);
        push(&mut out, &p.category);
        push(&mut out, &p.description);
    }
    ex::Format::ALL.iter().for_each(|f| push(&mut out, f.label()));
    ex::MxfVideoCodec::ALL.iter().for_each(|c| push(&mut out, c.label()));
    ex::Placement::ALL.iter().for_each(|p| push(&mut out, p.label()));
    [ex::FieldOrder::Progressive, ex::FieldOrder::UpperFirst, ex::FieldOrder::LowerFirst].iter().for_each(|f| push(&mut out, f.label()));
    [ex::BitrateMode::Cbr, ex::BitrateMode::Vbr1Pass, ex::BitrateMode::Vbr2Pass, ex::BitrateMode::Crf].iter().for_each(|m| push(&mut out, m.label()));
    [ex::H264Profile::Baseline, ex::H264Profile::Main, ex::H264Profile::High, ex::H264Profile::High10].iter().for_each(|p| push(&mut out, p.label()));
    crate::panels::export_mode::RANGES.iter().for_each(|(_, l)| push(&mut out, l));
    crate::panels::export_mode::PARS.iter().for_each(|(l, _)| push(&mut out, l));
    for template in videokit_project::gtemplate::builtin_templates() {
        push(&mut out, &template.name);
        push(&mut out, &template.category);
        push(&mut out, &template.description);
        template.controls.iter().for_each(|c| push(&mut out, &c.name));
    }
    // effect presets (Effects panel ▸ Presets)
    for p in videokit_engine::presets::builtin_presets() {
        push(&mut out, &p.name);
        push(&mut out, &p.description);
    }
    // every command (Keyboard Shortcuts dialog, History panel) and the shortcut contexts
    let app = crate::VideoApp::new(videokit_engine::Session::default(), &egui::Context::default());
    for c in app.session.shortcuts.commands() {
        push(&mut out, &c.label);
        push(&mut out, &c.category);
    }
    push(&mut out, videokit_engine::shortcuts::APPLICATION);
    videokit_engine::shortcuts::PANELS.iter().for_each(|p| push(&mut out, p));
    videokit_engine::shortcuts::PANELS.iter().for_each(|p| push(&mut out, videokit_engine::shortcuts::panel_label(p)));
    // metadata rows, item types and history entries of the demo project
    let mut s = videokit_engine::Session::default();
    let _ = s.execute("file.openDemoProject", serde_json::json!({}));
    for it in s.project.items.values() {
        push(&mut out, it.type_label());
        for f in videokit_engine::panels::metadata_fields(&s.project, it.id, String::from) {
            push(&mut out, f.section);
            push(&mut out, &f.name);
        }
    }
    // a clip's Dolby Vision caption, and every base layer name its label can show
    push(&mut out, videokit_engine::dolby_vision::CAPTION);
    for name in videokit_engine::dolby_vision::BaseLayer::NAMES {
        push(&mut out, name);
    }
    out
}

#[test]
fn tl_literals_are_found_and_unescaped() {
    let src = "a(tl!(\"Save\")); b(tl!(\"Say \\\"hi\\\"\\n\")); tl!(x); tlf!(\n    \"{n} file(s)\", n);";
    assert_eq!(tl_literals(src), ["Save", "Say \"hi\"\n", "{n} file(s)"]);
}

/// The interface is English whatever the saved preference or the system's locale says.
#[test]
fn the_interface_is_always_english() {
    let _english = English::hold();
    assert_eq!(LANGUAGES, &[("en", "English")]);
    assert!(EMBEDDED.is_empty(), "no translation catalogs");
    for value in ["system", "en", "de", "ja", "zh-tw", "nope"] {
        assert_eq!(lang_for_pref(value, &["de-DE".to_string(), "ja".to_string()]), Lang::EN, "{value}");
        assert_eq!(pref_lang(value, &crate::HostHooks::default()), Lang::EN, "{value}");
    }
    assert_eq!(code_lang("de"), None, "no other language is offered");
    assert_eq!(code(lang()), "en");
    assert_eq!(bcp47(Lang::EN), "en");
}

/// A saved language preference other than English still shows the interface in English.
#[test]
fn a_saved_language_preference_shows_english() {
    let _english = English::hold();
    let mut session = videokit_engine::Session::default();
    session.prefs.general.interface_language = "de".into();
    let ctx = egui::Context::default();
    let mut app = crate::VideoApp::new(session, &ctx);
    apply_language(&mut app, &ctx, "de");
    assert_eq!((app.ui.language.as_str(), lang()), ("en", Lang::EN));
    assert_eq!(t("Selection Tool"), "Selection Tool");
}

/// A search finds an item by its English label and not by another item's label.
#[test]
fn searches_match_english_labels() {
    let _english = English::hold();
    assert!(matches_query("Gaussian Blur", "gaussian"));
    assert!(matches_query("Gaussian Blur", "GAUSSIAN"));
    assert!(!matches_query("Gaussian Blur", "selection tool"));
}

#[test]
fn retired_feature_labels_stay_out_of_visible_names() {
    let source_labels = {
        let _english = English::hold();
        interface_strings()
    };
    for label in &source_labels {
        assert_eq!(retired_feature_label(label), None, "English display label: {label}");
    }
}

// Check presentation values, never compatibility ids, saved keys or user-supplied text.
// Ultra Key, Warp Stabilizer and Morph Cut are not retired: they stay the shipped labels until
// RFC-0029 decides the trademark names.
fn retired_feature_label(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    ["lumetri", "mercury transmit"].into_iter().find(|retired| {
        lower.match_indices(retired).any(|(start, _)| !retired.is_ascii() || lower[..start].chars().next_back().is_none_or(|c| !c.is_alphanumeric()))
    })
}

#[test]
fn display_guard_catches_retired_marks_without_banning_descriptive_terms() {
    for label in ["LUMETRI Color", "Enable Mercury Transmit", "Mercury Transmit"] {
        assert!(retired_feature_label(label).is_some(), "{label}");
    }
    for label in [
        "Color Grading",
        "Video Scopes",
        "Ultra Key",
        "Warp Stabilizer",
        "Morph Cut",
        "ウルトラキー",
        "Enable External Video Output",
        "Volumetric Rays",
        "Volumetrijske zrake",
    ] {
        assert_eq!(retired_feature_label(label), None, "{label}");
    }
}
