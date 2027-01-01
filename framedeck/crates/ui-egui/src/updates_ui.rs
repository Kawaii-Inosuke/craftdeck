//! Software updates. CraftDeck, the suite launcher, installs and updates FrameDeck, so the app's own
//! updater is switched off ([`Runtime::default`]): it never checks a server, opens no prompt, and
//! Help ▸ Check for Updates is not in the menus. The updater's dialogs stay for the control
//! channel's `ui.set {updater}`.

use serde_json::Value;

use crate::VideoApp;

#[cfg(not(target_arch = "wasm32"))]
use dojo_video91::ui::dialog::DialogHost;
#[cfg(not(target_arch = "wasm32"))]
use dojo_video91::update::stack_dialogs::{CheckChoice, UpdateCheckDialog, UpdateWords};
#[cfg(not(target_arch = "wasm32"))]
use dojo_video91::update::updater::{Action, Status, Updater};

#[cfg_attr(target_arch = "wasm32", derive(Default))]
pub(crate) struct Runtime {
    #[cfg(not(target_arch = "wasm32"))]
    updater: Updater,
    /// The update prompt and the check result dialog.
    #[cfg(not(target_arch = "wasm32"))]
    dialogs: DialogHost,
    /// The desktop app turns the check at start on; tests and the web build leave it off.
    #[cfg(not(target_arch = "wasm32"))]
    startup_check: bool,
    /// Always on: CraftDeck updates the app, never this app's updater.
    #[cfg(not(target_arch = "wasm32"))]
    disabled: bool,
    #[cfg(not(target_arch = "wasm32"))]
    check_requested: bool,
    /// The context of the last frame, to wake the UI when a check is queued from a menu callback.
    #[cfg(not(target_arch = "wasm32"))]
    repaint: Option<egui::Context>,
    pub(crate) manual_window_open: bool,
    /// A status the control channel holds in place of the updater's (`ui.set {updater}`); the
    /// check result dialog shows it until it is closed or cleared.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) status_override: Option<Status>,
    /// The interface-language generation the check dialog's words were resolved for.
    #[cfg(not(target_arch = "wasm32"))]
    words_generation: u64,
}

/// `ui.set {updater}`: puts the updater in a status without the network, or `null` to clear it.
/// `{status: checking|upToDate|failed|rateLimited|installing|ready|managed|updated|installFailed, detail?}`
/// shows that status in the check result dialog; `{available: {version, tag?, name?, url?}}`
/// offers a release, which opens the startup prompt.
///
/// The request is checked here and applied by the returned step, so a `ui.set` that another key refuses changes nothing.
pub(crate) fn check_status(v: &Value) -> Result<crate::control_holds::Apply, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if v.is_null() {
            return Ok(Box::new(|app: &mut crate::VideoApp| {
                app.updates_rt.status_override = None;
                app.updates_rt.manual_window_open = false;
            }));
        }
        let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
        if let Some(available) = v.get("available") {
            let version = text(available, "version").ok_or("`updater.available` needs `version`")?;
            let release = dojo_video91::update::Release {
                tag: text(available, "tag").unwrap_or_else(|| format!("v{version}")),
                version: dojo_video91::update::parse_version(&version),
                name: text(available, "name").unwrap_or_else(|| format!("FrameDeck {version}")),
                html_url: text(available, "url").unwrap_or_default(),
                ..Default::default()
            };
            return Ok(Box::new(move |app: &mut crate::VideoApp| app.updates_rt.updater.offer(release)));
        }
        let detail = text(v, "detail").unwrap_or_default();
        let status = match text(v, "status").ok_or("`updater` needs `status` or `available`")?.as_str() {
            "checking" => Status::Checking,
            "upToDate" => Status::UpToDate,
            "failed" => Status::Failed(detail),
            "rateLimited" => Status::RateLimited,
            "installing" => Status::Installing,
            "ready" => Status::Ready,
            "managed" => Status::Managed,
            "updated" => Status::Updated(detail),
            "installFailed" => Status::InstallFailed(detail),
            other => return Err(format!("unknown updater status `{other}`")),
        };
        Ok(Box::new(move |app: &mut crate::VideoApp| app.updates_rt.status_override = Some(status)))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = v;
        Err("the updater is not available in the web build".into())
    }
}

/// The web build derives `Default`: every field it keeps has one. The desktop updater and dialogs need building.
#[cfg(not(target_arch = "wasm32"))]
impl Default for Runtime {
    fn default() -> Self {
        Self {
            updater: Updater::new(&crate::UPDATE_APP, env!("CARGO_PKG_VERSION")).with_translator(translate),
            dialogs: DialogHost::new(),
            startup_check: false,
            // CraftDeck handles updates: the built-in updater never checks.
            disabled: true,
            check_requested: false,
            repaint: None,
            manual_window_open: false,
            status_override: None,
            words_generation: 0,
        }
    }
}

/// The updater's messages under the update prompt in the interface language: dojo-update passes its
/// English text and the values of its `{name}` placeholders each time it draws.
#[cfg(not(target_arch = "wasm32"))]
fn translate(text: &str, args: &[(&str, &str)]) -> String {
    crate::i18n::fmt(crate::i18n::t(text), args)
}

/// The check dialog's words in the interface language. Two of them have their wording in the catalogs
/// under Video's own keys: the menu item with its ellipsis (the dialog's title has none) and the
/// result message that names `{version}` and the app. They are bridged here to the dialog's
/// `{app} {running}` placeholders; a language without those rows keeps the English.
#[cfg(not(target_arch = "wasm32"))]
fn update_words() -> UpdateWords {
    use dojo_video91::i18n::{WordSet, Words};
    fn own(key: &str) -> Option<&str> {
        Some(crate::i18n::t(key)).filter(|text| *text != key)
    }
    UpdateWords::english().localized_in(&Words::new(|word| match word.english {
        "Check for Updates" => own("Check for Updates…").map(|text| text.trim_end_matches('…').to_owned()),
        "{app} {running} is the newest version." => own("FrameDeck {version} is currently the newest version available.")
            .map(|text| text.replace("Video", "{app}").replace("{version}", "{running}")),
        english => Some(crate::i18n::t(english).to_owned()),
    }))
}

/// The English texts of the update dialogs, for the catalog scan (`i18n/tests.rs`): the check
/// dialog's words, and the updater's own messages that `translate` handles. The update prompt's
/// own words are drawn by dojo-ui from the host's catalogs, which Video does not use.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn update_texts() -> Vec<&'static str> {
    use dojo_video91::i18n::WordSet;
    // The two bridged words are looked up under Video's own catalog keys (`update_words`).
    let mut out: Vec<&'static str> = UpdateWords::WORDS
        .iter()
        .map(|word| match word.english {
            "Check for Updates" => "Check for Updates…",
            "{app} {running} is the newest version." => "FrameDeck {version} is currently the newest version available.",
            english => english,
        })
        .collect();
    out.extend(["Couldn't start the update ({error})", "Save or close your open work first; the update restarts the app."]);
    out
}

impl VideoApp {
    /// Whether the app asks for a newer release when it starts (off until the desktop app turns it on).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_startup_update_check(&mut self, on: bool) {
        self.updates_rt.startup_check = on;
    }

    /// Turn the updater off (it already is: CraftDeck updates the app).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn disable_updates(&mut self) {
        self.updates_rt.disabled = true;
        self.updates_rt.startup_check = false;
    }
}

pub(crate) fn check(app: &mut VideoApp) -> Result<Value, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if app.updates_rt.disabled {
            return Err("Updates are managed by CraftDeck.".into());
        }
        app.updates_rt.check_requested = true;
        app.updates_rt.manual_window_open = true;
        if let Some(ctx) = &app.updates_rt.repaint {
            ctx.request_repaint();
        }
        Ok(Value::Null)
    }
    #[cfg(target_arch = "wasm32")]
    {
        app.updates_rt.manual_window_open = true;
        Ok(Value::Null)
    }
}

pub(crate) fn tick(app: &mut VideoApp, ctx: &egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let rt = &mut app.updates_rt;
        rt.repaint = Some(ctx.clone());
        if rt.disabled {
            return;
        }
        if std::mem::take(&mut rt.check_requested) {
            rt.updater.check_now();
        } else if rt.startup_check {
            rt.updater.check_at_start();
        }
        rt.updater.tick(ctx);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (app, ctx);
}

pub(crate) fn show(app: &mut VideoApp, ui: &mut egui::Ui) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if app.updates_rt.disabled {
            return;
        }
        let ctx = &ui.ctx().clone();
        // The restart helper is scheduled before the app closes, so no update starts over unsaved work.
        let clean = !app.session.is_dirty();
        let rt = &mut app.updates_rt;
        let action = rt.updater.run(&mut rt.dialogs, clean);
        let status = rt.status_override.as_ref().unwrap_or_else(|| rt.updater.status());
        rt.manual_window_open = result_window_open(rt.manual_window_open, status, rt.check_requested);
        sync_check_dialog(rt);
        // Production's update dialogs stood their buttons at the end edge, the main one filled.
        dojo_video91::ui::runtime::env::with_env(
            ui,
            |overrides| {
                overrides.values.set(dojo_video91::ui::sections::DialogFooterLook::End);
            },
            |ui| rt.dialogs.run(ui),
        );
        if let Some(result) = rt.dialogs.take::<UpdateCheckDialog>() {
            match result.ok() {
                Some(CheckChoice::CheckAgain | CheckChoice::CheckNow) => rt.check_requested = true,
                // The next pass's `run` asks the window to close once nothing is unsaved.
                Some(CheckChoice::RestartToUpdate) => {
                    rt.updater.restart_to_update();
                    ctx.request_repaint();
                }
                // OK, Esc and the close box: a held status goes, else the updater's.
                _ => {
                    rt.manual_window_open = false;
                    if rt.status_override.take().is_none() {
                        rt.updater.dismiss_status();
                    }
                }
            }
        }
        // The dialogs' release-notes links go through `Cx::open_url` into the frame's open
        // requests, which `links::drain_open_requests` runs; only the updater's own action is
        // handed over here.
        match action {
            Action::OpenUrl(url) => crate::links::open(app, ctx, &url),
            Action::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }

    #[cfg(target_arch = "wasm32")]
    if app.updates_rt.manual_window_open {
        use dojo_video91::ui::contract::Bind;
        use dojo_video91::ui::dialog::Prompt;
        use dojo_video91::ui::sections::{DialogRole, FooterButton};

        let mut still_open = true;
        let shown = Prompt::new(tl!("FrameDeck Updates"), tl!("Update check is not supported in the web browser."))
            .automation_key("updates.unsupported")
            .opened(Bind::bound(&mut still_open))
            .answers([FooterButton::new(tl!("OK"), DialogRole::Accept)])
            .show(ui);
        if shown.picked.is_some() || shown.closed.is_some() || !still_open {
            app.updates_rt.manual_window_open = false;
        }
    }
}

/// Whether the check result dialog shows this frame. It answers Help ▸ Check for Updates until the
/// requested check ends, and it shows whenever the status is not idle: at the first start after an
/// update, the check at start leaves `Updated` or `InstallFailed`. A check that finds a release
/// leaves the status idle and the startup prompt takes over, so the dialog closes then.
#[cfg(not(target_arch = "wasm32"))]
fn result_window_open(open: bool, status: &Status, check_requested: bool) -> bool {
    !matches!(status, Status::Idle) || (open && check_requested)
}

/// Opens the check result dialog on the host while it should show and feeds it the updater's
/// status, or closes it once it should not.
#[cfg(not(target_arch = "wasm32"))]
fn sync_check_dialog(rt: &mut Runtime) {
    use dojo_video91::ui::dialog::StackDialog;
    if !rt.manual_window_open {
        if let Some(id) = rt.dialogs.get::<UpdateCheckDialog>().map(StackDialog::id) {
            rt.dialogs.close_by_id(id);
        }
        return;
    }
    let status = rt.status_override.clone().unwrap_or_else(|| rt.updater.status().clone());
    let generation = crate::i18n::generation();
    if let Some(dialog) = rt.dialogs.get_mut::<UpdateCheckDialog>() {
        // The dialog keeps its words as resolved text: after a language change, give the same dialog (status,
        // focus and all) new words.
        if rt.words_generation != generation {
            let old = std::mem::replace(dialog, UpdateCheckDialog::new(env!("CARGO_PKG_VERSION")));
            *dialog = old.words(update_words());
            rt.words_generation = generation;
        }
        dialog.set_status(status);
    } else {
        let mut dialog = UpdateCheckDialog::new(env!("CARGO_PKG_VERSION")).words(update_words());
        dialog.set_status(status);
        rt.dialogs.open(dialog);
        rt.words_generation = generation;
    }
}

/// Starts an update that waits for the app to exit. Called from `on_exit`; dropping the updater
/// does the same, and later calls do nothing.
pub(crate) fn exiting(app: &mut VideoApp) {
    #[cfg(not(target_arch = "wasm32"))]
    app.updates_rt.updater.start_pending_update();
    #[cfg(target_arch = "wasm32")]
    let _ = app;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every status but Idle opens the result dialog by itself; Idle keeps it open only while a
    /// requested check is still queued.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn result_window_shows_every_status_but_idle() {
        let shown = [
            Status::Checking,
            Status::UpToDate,
            Status::Failed("offline".into()),
            Status::Installing,
            Status::Ready,
            Status::Managed,
            Status::Updated("1.2.3".into()),
            Status::InstallFailed("access denied".into()),
        ];
        for status in &shown {
            assert!(result_window_open(false, status, false), "{status:?} opens the dialog without a requested check");
        }
        assert!(!result_window_open(false, &Status::Idle, false));
        assert!(!result_window_open(true, &Status::Idle, false), "a check that found a release closes it");
        assert!(result_window_open(true, &Status::Idle, true), "a queued check keeps it open");
        assert!(!result_window_open(false, &Status::Idle, true), "a queued check does not open it");
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod managed_tests {
    /// CraftDeck updates the app: the built-in updater is off from the start, never checks at
    /// start, and a manual check says CraftDeck manages updates.
    #[test]
    fn the_app_never_asks_the_built_in_updater() {
        let ctx = egui::Context::default();
        let mut app = crate::VideoApp::new(videokit_engine::Session::default(), &ctx);
        assert!(app.updates_rt.disabled);
        app.set_startup_update_check(true);
        super::tick(&mut app, &ctx);
        assert!(matches!(app.updates_rt.updater.status(), super::Status::Idle), "no check started");
        assert_eq!(super::check(&mut app).unwrap_err(), "Updates are managed by CraftDeck.");
    }

    /// Help has no Check for Updates row.
    #[test]
    fn help_has_no_update_check() {
        let app = crate::VideoApp::new(videokit_engine::Session::default(), &egui::Context::default());
        let bar = crate::menu_model::build(&app);
        assert!(bar.items().into_iter().all(|item| item.command.id != "app.checkForUpdates"));
    }
}
