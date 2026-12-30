//! Updates: CraftDeck installs every update of SketchDeck (one installer for CraftDeck, SketchDeck,
//! FrameDeck and MotionDeck), so SketchDeck has no updater of its own. A request to check
//! (`help.checkForUpdates`, `app.checkForUpdates`) only says so. The framework's dialog host
//! ([`FigApp::framework_dialogs`]) still runs here, after the main window's UI.

use crate::FigApp;
use crate::i18n::tr;

/// A request to check for updates: CraftDeck does that.
pub(crate) fn check(app: &mut FigApp) {
    app.toast(tr("Updates are managed by CraftDeck."));
}

/// One frame of the framework's dialogs, in the main window only.
pub(crate) fn show(app: &mut FigApp, ui: &mut egui::Ui) {
    if ui.ctx().viewport_id() != egui::ViewportId::ROOT {
        return;
    }
    app.framework_dialogs.run(ui);
}

#[cfg(test)]
mod tests {
    use lumen_engine::Session;

    use super::*;
    use crate::NoServices;

    /// What a request to check for updates says.
    const MANAGED: &str = "Updates are managed by CraftDeck.";

    #[test]
    fn a_check_for_updates_says_craftdeck_manages_them() {
        let mut app = FigApp::new(Session::empty(), Box::new(NoServices));
        check(&mut app);
        assert_eq!(app.ui.toast.as_ref().map(|t| t.0.as_str()), Some(MANAGED));
        assert_eq!(tr(MANAGED), MANAGED);
        for id in ["help.checkForUpdates", "app.checkForUpdates"] {
            app.ui.toast = None;
            crate::menus::invoke(&mut app, id);
            assert_eq!(app.ui.toast.as_ref().map(|t| t.0.as_str()), Some(MANAGED), "{id}");
        }
    }

    #[test]
    fn sketchdeck_has_no_updater_of_its_own() {
        let src = include_str!("../lumen_update.rs");
        for gone in ["ureq", "api.github.com", "figma-opensource", "fn tick", "Command::new"] {
            assert!(!src.contains(gone), "lumen_update.rs still has {gone:?}");
        }
        assert!(crate::lumen_update::version().is_none_or(|v| !v.trim().is_empty()));
    }
}
