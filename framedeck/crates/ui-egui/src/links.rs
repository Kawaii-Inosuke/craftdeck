//! Opening web addresses in the system browser (speech model pages, update notes), the dialog for
//! an address the browser couldn't open, and the hover hints of the Help menu's rows.

use std::sync::Arc;

use dojo_video91::ui::buttons::Button;
use dojo_video91::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use dojo_video91::ui::dialog::Prompt;
use dojo_video91::ui::layout_components::Row;
use dojo_video91::ui::runtime::commands::{ClipItem, ClipboardHandle};
use dojo_video91::ui::runtime::open::{OpenRequest, request_open, run as run_open};
use dojo_video91::ui::sections::{DialogRole, FooterButton};
use dojo_video91::ui::text::SelectableText;

/// A link the web browser couldn't open (`ui.failedLink`): the address and the reason.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FailedLink {
    pub url: String,
    pub error: String,
}

/// What a Help menu item does, shown when the pointer rests on it.
pub fn menu_hint(command: &str) -> Option<String> {
    Some(
        match command {
            "help.revealLogFiles" => tl!("Saves this session's log and shows it in your file manager."),
            "help.systemCompatibilityReport" => tl!("Shows a report on this computer."),
            "help.systemInfo" => tl!("Shows this computer's details to copy into a bug report."),
            "app.about" => tl!("Shows the version and credits in a FrameDeck window."),
            _ => return None,
        }
        .to_string(),
    )
}

/// Open `url` in the system browser (a new tab on the web). The request joins the frame's open
/// requests (`FrameOutput::opened`), which [`drain_open_requests`] runs at the start of the next
/// frame, which this asks for at once; a browser that can't be opened then shows the address until it is closed
/// ([`show_failed`]), so the click is never silently lost. `_app` takes no part: the failure
/// reaches it through the drain.
pub fn open(_app: &mut crate::VideoApp, ctx: &egui::Context, url: &str) {
    request_open(ctx, OpenRequest::url(url, true));
    ctx.request_repaint();
}

/// Once per frame from `framework::before_input`, with the `opened` and `open_failures` of the
/// frame output it took: runs each request, in order, through the one runner `open::run`, then
/// routes the failures (URL failures to the failed-link dialog, file and reveal failures to the
/// status). The lists belong to the frame that took them, so a second pass of a frame runs nothing
/// twice.
pub(crate) fn drain_open_requests(app: &mut crate::VideoApp, ctx: &egui::Context, opened: Vec<OpenRequest>, failures: Vec<(OpenRequest, String)>) {
    for request in opened {
        if let Err(error) = run_open(ctx, &request) {
            route_failures(app, vec![(request, error)]);
        }
    }
    // A `Reveal` worker reports a late failure into `open_failures` (`open::run`).
    route_failures(app, failures);
}

/// Hands each failed request to the user: a URL to the failed-link dialog with the reason, a file
/// or a folder to reveal to the status line.
fn route_failures(app: &mut crate::VideoApp, failures: Vec<(OpenRequest, String)>) {
    for (request, error) in failures {
        match request {
            OpenRequest::Url { url, .. } => {
                log::warn!("can't open {url} in the browser: {error}");
                // the click said it opened the link before the browser was asked: that is withdrawn
                if app.ui.status == tlf!("Opened {url}", url = url.as_str()) {
                    app.ui.status.clear();
                }
                app.ui.failed_link = Some(FailedLink { url, error });
            }
            OpenRequest::File(path) => {
                log::warn!("can't open {}: {error}", path.display());
                app.ui.status = tlf!("Couldn't open {path}: {error}", path = path.display(), error);
            }
            OpenRequest::Reveal(path) => {
                log::warn!("can't show {} in the file manager: {error}", path.display());
                app.ui.status = tlf!("Couldn't show {path} in the file manager: {error}", path = path.display(), error);
            }
            _ => app.ui.status = error,
        }
    }
}

/// The dialog for a link the browser couldn't open: the reason, then the address in a read-only field you can select
/// from, with Copy. It stays until Close or Escape, so the address is still there
/// after switching to another window. Automation keys: `failedLink`, `failedLink.url`,
/// `failedLink.copy`, `failedLink.close`.
pub fn show_failed(app: &mut crate::VideoApp, ui: &mut egui::Ui) {
    let Some(link) = app.ui.failed_link.clone() else { return };
    let url = link.url.as_str();
    let mut still_open = true;
    // The reason comes first, then what to do, as production read: the instruction is the message when there is no
    // reason, else a paragraph under it.
    let instruction = tl!("Open this address in your browser yourself:");
    let prompt = if link.error.is_empty() {
        Prompt::new(tl!("Couldn't open your web browser"), instruction)
    } else {
        Prompt::new(tl!("Couldn't open your web browser"), link.error.clone()).paragraph(instruction)
    };
    let prompt = prompt
        .automation_key("failedLink")
        .opened(Bind::bound(&mut still_open))
        .extras(move |ui| {
            Row::new().show(ui, |ui, _| {
                // The whole address, selectable and wrapping where it runs long, as production showed it; Copy beside it.
                let _ = SelectableText::new(tl!("Link address"), url).multiline().automation_key("failedLink.url").show(ui);
                if Button::new(tl!("Copy")).automation_key("failedLink.copy").show(ui).clicked() {
                    ClipboardHandle::of(ui.ctx()).put(&[ClipItem::Text(Arc::from(url))]);
                }
            });
        })
        .answers([FooterButton::new(tl!("Close"), DialogRole::Cancel).key("close")]);
    // Production's was one of its small dialogs, not a message box: the bold title centred on its title bar.
    let shown = dojo_video91::ui::runtime::env::with_env(ui, crate::panels::dialogs::small_window, |ui| prompt.show(ui));
    // Close, Escape and the close action all answer or close; any other frame keeps the dialog.
    if shown.picked.is_some() || shown.closed.is_some() || !still_open {
        app.ui.failed_link = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An address the tests hand to the browser.
    const GUIDE: &str = "https://example.com/guide";
    const NOTES: &str = "https://example.com/notes";

    type Dialog<'a> = egui_kittest::Harness<'a, crate::VideoApp>;

    #[derive(Clone, Default)]
    struct SharedClipboard(Arc<std::sync::Mutex<dojo_video91::platform::clipboard::MemoryClipboard>>);

    impl dojo_video91::platform::clipboard::ClipboardBackend for SharedClipboard {
        fn write(&mut self, flavors: &[dojo_video91::platform::clipboard::Flavor]) -> Result<usize, dojo_video91::platform::clipboard::ClipboardError> {
            self.0.lock().unwrap().write(flavors)
        }
        fn read(&mut self, mimes: &[&str], limit: u64) -> Result<Option<dojo_video91::platform::clipboard::Flavor>, dojo_video91::platform::clipboard::ClipboardError> {
            self.0.lock().unwrap().read(mimes, limit)
        }
        fn read_image(&mut self, limit: u64) -> Result<Option<dojo_video91::platform::clipboard::ClipboardImage>, dojo_video91::platform::clipboard::ClipboardError> {
            self.0.lock().unwrap().read_image(limit)
        }
        fn read_files(&mut self, limit: usize) -> Result<Option<Vec<std::path::PathBuf>>, dojo_video91::platform::clipboard::ClipboardError> {
            self.0.lock().unwrap().read_files(limit)
        }
        fn has(&mut self, mimes: &[&str]) -> bool {
            self.0.lock().unwrap().has(mimes)
        }
    }

    /// A harness that draws only the failed-link dialog, on a context with the runtime and its
    /// in-memory clipboard (`HostServices::headless`).
    fn dialog<'a>(clipboard: SharedClipboard) -> Dialog<'a> {
        let app = crate::VideoApp::new(videokit_engine::Session::default(), &egui::Context::default());
        let mut harness =
            egui_kittest::Harness::builder().with_size(egui::vec2(800.0, 600.0)).build_ui_state(|ui, app: &mut crate::VideoApp| show_failed(app, ui), app);
        let mut services = crate::framework::HostServices::headless();
        services.clipboard = dojo_video91::platform::clipboard::Clipboard::new(clipboard);
        crate::framework::install_headless_with(&harness.ctx, Arc::new(dojo_video91::window::system::NoWindows), services);
        harness.ctx.global_style_mut(|style| style.animation_time = 0.0);
        passes(&mut harness, 1);
        harness
    }

    /// Runs `n` frames, each after the runtime's input hook, as the app's `raw_input_hook` does.
    fn passes(harness: &mut Dialog<'_>, n: usize) {
        for _ in 0..n {
            let ctx = harness.ctx.clone();
            crate::framework::before_input(&ctx, harness.state_mut());
            harness.step();
        }
    }

    /// The node the dialog keys `key`, if it is shown.
    fn node<'t>(harness: &'t Dialog<'_>, key: &'static str) -> Option<egui_kittest::Node<'t>> {
        use egui_kittest::kittest::Queryable as _;
        harness.query_by(move |node| node.author_id() == Some(key))
    }

    /// Hands the dialog a browser failure for `url`, as the open-request drain does.
    fn fail(harness: &mut Dialog<'_>, url: &str) {
        route_failures(harness.state_mut(), vec![(OpenRequest::url(url, true), "no browser".into())]);
        passes(harness, 3);
    }

    /// The failed-link dialog shows the address until it is closed, and Copy copies it.
    #[test]
    fn failed_link_dialog_keeps_the_address_until_closed() {
        let clipboard = SharedClipboard::default();
        let mut harness = dialog(clipboard.clone());
        assert!(node(&harness, "failedLink").is_none(), "no dialog without a failed link");
        fail(&mut harness, GUIDE);
        assert_eq!(node(&harness, "failedLink.url").and_then(|n| n.value()).as_deref(), Some(GUIDE), "address shown");

        node(&harness, "failedLink.copy").expect("Copy button").click();
        passes(&mut harness, 3);
        let copied = dojo_video91::platform::clipboard::Clipboard::new(clipboard).read_text().ok().flatten();
        assert_eq!(copied.as_deref(), Some(GUIDE));

        // Other frames (another window in front) don't close it; Close does.
        passes(&mut harness, 3);
        assert!(harness.state().ui.failed_link.is_some());
        assert!(node(&harness, "failedLink.url").is_some());
        node(&harness, "failedLink.close").expect("Close button").click();
        passes(&mut harness, 3);
        assert_eq!(harness.state().ui.failed_link, None);
        assert!(node(&harness, "failedLink").is_none());

        // Escape closes it too.
        fail(&mut harness, NOTES);
        assert!(harness.state().ui.failed_link.is_some());
        harness.key_press(egui::Key::Escape);
        passes(&mut harness, 3);
        assert_eq!(harness.state().ui.failed_link, None);
    }

    /// A browser failure goes to the failed-link dialog with its reason; a file or folder that
    /// can't be opened or shown goes to the status line; never both.
    #[test]
    fn an_open_failure_reaches_the_failed_link_or_the_status() {
        let mut app = crate::VideoApp::new(videokit_engine::Session::default(), &egui::Context::default());
        let status = app.ui.status.clone();
        route_failures(&mut app, vec![(OpenRequest::url(NOTES, true), "no browser".to_string())]);
        assert_eq!(app.ui.failed_link, Some(FailedLink { url: NOTES.into(), error: "no browser".into() }));
        assert_eq!(app.ui.status, status, "a link failure leaves the status alone");

        for request in [OpenRequest::File("/tmp/cut.mp4".into()), OpenRequest::Reveal("/tmp/renders".into())] {
            app.ui.failed_link = None;
            app.ui.status = status.clone();
            route_failures(&mut app, vec![(request.clone(), "permission denied".to_string())]);
            assert!(app.ui.status.contains("permission denied"), "{request:?}: {}", app.ui.status);
            assert_eq!(app.ui.failed_link, None, "{request:?} opens no failed-link dialog");
        }
    }

    #[test]
    fn help_menu_items_say_what_they_do() {
        use dojo_video91::menu::{MenuRole, Node};
        /// The (command id, tooltip) of every item under `nodes`, submenus included.
        fn items(nodes: &[Node], out: &mut Vec<(String, Option<String>)>) {
            for node in nodes {
                match node {
                    Node::Item(item) => out.push((item.command.id.clone(), item.tooltip.clone())),
                    Node::Submenu { children, .. } => items(children, out),
                    _ => {}
                }
            }
        }
        let bar = crate::menu_model::build(&crate::VideoApp::new(videokit_engine::Session::default(), &egui::Context::default()));
        let help = bar.menus.iter().find(|menu| menu.role == MenuRole::Help).expect("a Help menu");
        let mut rows = Vec::new();
        items(&help.children, &mut rows);
        assert!(rows.len() >= 3, "{rows:?}");
        // Every Help row says what it does; none opens a web page.
        for (id, tip) in &rows {
            let tip = tip.as_deref().unwrap_or_else(|| panic!("{id} has no hover hint"));
            assert!(!tip.starts_with("https://"), "{id}: {tip}");
        }
        assert_eq!(menu_hint("edit.undo"), None);
    }
}
