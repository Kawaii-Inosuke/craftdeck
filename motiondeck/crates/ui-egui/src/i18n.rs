//! Interface text. The interface is English only: strings in code are English and are shown as
//! written, whatever the system's locale or a saved language preference says (the saved
//! `general.language` value is kept so old settings files load, and ignored). The lookups below
//! (`label`, `entry`, `submenu`, `tr`, ...) stay, with no translation catalogs behind them.

use crate::MotionApp;

/// Effect names, keyed by effect id (#821).
pub(crate) mod effects;
/// Interface text below the menu bar (see the module docs).
pub(crate) mod ui;
use motionkit_engine::menus::{MenuEntry, MenuNode};
pub(crate) use ui::set_current;
pub use ui::{tr, tr_args};

/// The active interface language: always `en`.
pub(crate) fn language(_app: &MotionApp) -> &'static str {
    "en"
}

/// Whether the current interface language reads right-to-left: never (English only).
pub(crate) fn is_rtl() -> bool {
    false
}

/// Kept for the web build, which passes the page's locales in: the interface is English only, so
/// they are ignored.
pub fn set_system_locales(_requested: Option<String>, _browser: Vec<String>) {}

/// A menu row's label as drawn: `source` (English only).
pub(crate) fn label<'a>(_app: &MotionApp, _command: &str, source: &'a str) -> &'a str {
    source
}

/// A command's label drawn outside the menu bar (the dock's tab titles, the workspace bar):
/// `source` as written.
pub(crate) fn command_label<'a>(_command: &str, source: &'a str) -> &'a str {
    tr(source)
}

/// A Settings page's title as drawn.
pub(crate) fn settings_page_title(title: &str) -> &str {
    tr(title)
}

/// The text a context menu draws for an item that runs `command` with `params` (#1308): an
/// `effect.apply` item draws the effect's name as the Effect menu does, anything else `source`.
pub(crate) fn context_item(command: &str, params: &serde_json::Value, source: &str) -> String {
    if command == "effect.apply"
        && let Some(id) = params.get("effect").and_then(|v| v.as_str())
    {
        return effects::name(id, source);
    }
    tr(source).to_string()
}

/// A menu entry's label as drawn: the generated Effect menu's entries draw the effect's name,
/// every other entry what the menu builder computed (`shown`).
pub(crate) fn entry(_app: &MotionApp, e: &MenuEntry, shown: String) -> String {
    if e.command == "effect.apply"
        && let Some(id) = e.params.get("effect").and_then(|v| v.as_str())
    {
        return effects::name(id, &e.label);
    }
    shown
}

/// The label to draw for a generated Effect-menu category submenu, or `None` for every other
/// submenu (whose label goes through [`submenu`]). The generated submenus are the only ones whose
/// children are all `effect.apply` entries (#821).
pub(crate) fn effect_category(children: &[MenuNode], source: &str) -> Option<String> {
    (!children.is_empty() && children.iter().all(|c| matches!(c, MenuNode::Item(e) if e.command == "effect.apply"))).then(|| effects::category(source))
}

/// A submenu's label as drawn: `shown`.
pub(crate) fn submenu(_app: &MotionApp, _source: &str, shown: String) -> String {
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_is_english_whatever_the_saved_language() {
        let mut app = MotionApp::new(motionkit_engine::Session::default());
        for stored in ["en", "system", "ja", "zh-hans", "de", "ar", "hi", "xx"] {
            app.session.prefs.general.language = stored.into();
            assert_eq!(language(&app), "en", "{stored}");
            assert_eq!(label(&app, "app.about", "Settings..."), "Settings...");
            assert_eq!(submenu(&app, "Edit", "Edit".into()), "Edit");
        }
        assert!(!is_rtl());
    }

    #[test]
    fn labels_pass_through_unchanged() {
        assert_eq!(command_label("window.panel", "Project"), "Project");
        assert_eq!(command_label("window.panel", "Comp 1"), "Comp 1");
        assert_eq!(settings_page_title("Type"), "Type");
        assert_eq!(context_item("edit.clear", &serde_json::json!({}), "Delete"), "Delete");
    }
}
