//! The Agent panel (Home's right side and the Agent tab in a file): connect the AI apps on this
//! computer. The designing itself is asked for in the AI app, which draws in this window.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use egui::{Align, CornerRadius, Layout, Margin, RichText, Stroke, Ui, vec2};

use crate::ai_apps::{self, AiApp, Bridge, Status};
use crate::i18n::{tr, trf};
use crate::theme::{Tokens, regular, semibold};
use crate::widgets::PAD;
use crate::a11y;

/// Home's panel.
pub const WIDTH: f32 = 288.0;
/// How often the AI apps' settings are read again while the panel shows.
const EVERY: Duration = Duration::from_secs(4);

/// What the last look at the computer found. It is taken on a thread of its own.
struct Found {
    at: Option<Instant>,
    looking: bool,
    bridge: Option<Bridge>,
    apps: Vec<(AiApp, Status)>,
    connecting: Option<AiApp>,
    /// What came of the last Connect.
    note: Option<(AiApp, Result<(), String>)>,
    copied: bool,
}

static FOUND: Mutex<Found> =
    Mutex::new(Found { at: None, looking: false, bridge: None, apps: Vec::new(), connecting: None, note: None, copied: false });

fn found() -> std::sync::MutexGuard<'static, Found> {
    FOUND.lock().unwrap_or_else(PoisonError::into_inner)
}

fn look(ctx: &egui::Context) {
    let first = {
        let mut f = found();
        if f.looking || f.at.is_some_and(|at| at.elapsed() < EVERY) {
            return;
        }
        f.looking = true;
        f.at.is_none()
    };
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let bridge = ai_apps::bridge();
        if first && let Some(b) = &bridge {
            ai_apps::refresh_entries(b);
        }
        let apps = AiApp::ALL.map(|a| (a, a.status())).to_vec();
        let mut f = found();
        let changed = f.at.is_none() || f.apps != apps || f.bridge != bridge;
        (f.bridge, f.apps, f.at, f.looking) = (bridge, apps, Some(Instant::now()), false);
        drop(f);
        if changed {
            ctx.request_repaint();
        }
    });
}

fn connect(ctx: &egui::Context, app: AiApp, bridge: Bridge) {
    {
        let mut f = found();
        f.connecting = Some(app);
        f.note = None;
    }
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let result = app.connect(&bridge);
        let status = app.status();
        let mut f = found();
        f.connecting = None;
        f.note = Some((app, result));
        if let Some(row) = f.apps.iter_mut().find(|(a, _)| *a == app) {
            row.1 = status;
        }
        drop(f);
        ctx.request_repaint();
    });
}

/// The whole panel, filling `ui`.
pub fn show(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    #[cfg(not(test))]
    look(&ctx);
    // Tests show a finished look, and never read this computer's own AI apps.
    #[cfg(test)]
    {
        let _ = look;
        let mut f = found();
        if f.at.is_none() {
            f.at = Some(Instant::now());
            f.bridge = Some(Bridge { node: "node".into(), server: "server.js".into() });
            f.apps = AiApp::ALL.map(|a| (a, if a == AiApp::ClaudeDesktop { Status::Connected } else { Status::NotInstalled })).to_vec();
        }
    }
    let t = Tokens::get(&ctx);
    egui::ScrollArea::vertical().id_salt("ai_panel").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::NONE.inner_margin(Margin::symmetric(PAD as i8, 16)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            text(ui, tr("Design with AI"), semibold(15.0), t.text);
            text(ui, tr("Connect the AI app you use. Then ask it for a design, and it draws in SketchDeck."), regular(11.0), t.text_secondary);
            ui.add_space(8.0);
            body(ui, &t);
        });
    });
}

fn body(ui: &mut Ui, t: &Tokens) {
    let ctx = ui.ctx().clone();
    let mut f = found();
    if f.at.is_none() {
        ui.spinner();
        return;
    }
    let Some(bridge) = f.bridge.clone() else {
        text(ui, tr("This copy of SketchDeck can't connect to AI apps. Install SketchDeck again to fix it."), regular(11.0), t.danger);
        return;
    };
    let mut start = None;
    for (app, status) in f.apps.iter().filter(|(_, s)| *s != Status::NotInstalled) {
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(22.0);
                ui.label(RichText::new(app.label()).font(semibold(12.0)).color(t.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if f.connecting == Some(*app) {
                        ui.spinner();
                    } else if *status == Status::Connected {
                        ui.label(RichText::new(format!("✓ {}", tr("Connected"))).font(semibold(10.5)).color(t.success));
                    } else if button(ui, t, tr("Connect"), &trf("Connect {name}", &[("name", &app.label())])) && f.connecting.is_none() {
                        start = Some(*app);
                    }
                });
            });
            match &f.note {
                Some((a, Ok(()))) if a == app => {
                    let how = if *app == AiApp::ClaudeDesktop && cfg!(windows) {
                        tr("Done. Now quit Claude (right-click its icon near the clock, Quit) and open it again.").to_string()
                    } else {
                        trf("Done. Now close {name} and open it again.", &[("name", &app.label())])
                    };
                    text(ui, &how, regular(10.5), t.text);
                }
                Some((a, Err(e))) if a == app => text(ui, e, regular(10.5), t.danger),
                _ => {}
            }
        });
    }
    if let Some(app) = start {
        drop(f);
        connect(&ctx, app, bridge);
        return;
    }
    if f.apps.iter().all(|(_, s)| *s == Status::NotInstalled) {
        card(ui, t, |ui| {
            text(ui, tr("No AI app was found on this computer."), regular(11.0), t.text);
            if button(ui, t, tr("Get Claude"), tr("Get Claude")) {
                ctx.open_url(egui::OpenUrl::new_tab("https://claude.ai/download"));
            }
        });
    }
    card(ui, t, |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(22.0);
            ui.label(RichText::new(tr("Another AI app")).font(semibold(12.0)).color(t.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, t, tr("Copy"), tr("Copy the setup text")) {
                    ctx.copy_text(ai_apps::setup_text(&bridge));
                    f.copied = true;
                }
            });
        });
        let how = if f.copied { tr("Copied. Paste it in that app's MCP settings.") } else { tr("Copies a setup text to paste in that app's MCP settings.") };
        text(ui, how, regular(10.5), t.text_secondary);
    });
    let missing: Vec<&str> = f.apps.iter().filter(|(_, s)| *s == Status::NotInstalled).map(|(a, _)| a.label()).collect();
    if !missing.is_empty() {
        ui.add_space(4.0);
        text(ui, &trf("Not on this computer: {names}", &[("names", &missing.join(", "))]), regular(10.0), t.text_tertiary);
    }
}

fn text(ui: &mut Ui, s: &str, font: egui::FontId, color: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(s).font(font).color(color)).wrap());
}

fn card(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui)) {
    let frame = egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(10));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    ui.add_space(2.0);
}

/// `name`: what a screen reader calls it.
fn button(ui: &mut Ui, t: &Tokens, label: &str, name: &str) -> bool {
    let b = egui::Button::new(RichText::new(label).font(semibold(10.5)).color(t.accent_on)).fill(t.accent).corner_radius(CornerRadius::same(6));
    let resp = ui.add(b.min_size(vec2(0.0, 22.0)));
    a11y::named_button(&resp, name);
    resp.clicked()
}
