//! The one CraftDeck screen.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Frame, Layout, Margin, Rect, RichText,
    Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

use crate::apps::{self, APPS};
use crate::assistants::{self, AiApp, Server, Status};
use crate::settings::{Settings, Theme};
use crate::update::{self, Phase, Updater};
use crate::{agents, platform};

const BOLD: &str = "bold";

/// The 91Ninjas colours for one theme.
#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    card: Color32,
    card_hover: Color32,
    border: Color32,
    text: Color32,
    muted: Color32,
    faint: Color32,
    yellow: Color32,
    orange: Color32,
    switch_on: Color32,
    switch_knob_on: Color32,
    switch_off: Color32,
    green: Color32,
}

impl Palette {
    fn of(theme: Theme) -> Self {
        let hex = |h: u32| Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8);
        match theme {
            Theme::Light => Self {
                bg: hex(0xFFFFF5),
                card: hex(0xFFFBEE),
                card_hover: hex(0xFFF5C4),
                border: hex(0xEAE3CC),
                text: hex(0x130E00),
                muted: hex(0x4A4A4A),
                faint: hex(0x9A968A),
                yellow: hex(0xFFE430),
                orange: hex(0xFF9E26),
                switch_on: hex(0x130E00),
                switch_knob_on: hex(0xFFFFF5),
                switch_off: hex(0xD9D3C0),
                green: hex(0x2E9E5B),
            },
            Theme::Dark => Self {
                bg: hex(0x15120B),
                card: hex(0x1F1B13),
                card_hover: hex(0x2E2914),
                border: hex(0x37301F),
                text: hex(0xFFFBEE),
                muted: hex(0xC2BCAC),
                faint: hex(0x7D776A),
                yellow: hex(0xFFE430),
                orange: hex(0xFF9E26),
                switch_on: hex(0xC6FB50),
                switch_knob_on: hex(0x130E00),
                switch_off: hex(0x4A4433),
                green: hex(0x7BD88F),
            },
        }
    }
}

/// What the background thread found out about each app's version.
#[derive(Clone, Debug, Default)]
enum Version {
    #[default]
    Checking,
    Known(String),
    Unknown,
}

/// One AI app's row in the "AI apps on this computer" list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Connected,
    NotConnected,
    /// The last try to connect it didn't work.
    Failed,
    /// Being connected or disconnected now.
    Working,
}

/// What the background work found out about the AI apps; the screen only reads it.
#[derive(Debug, Default)]
struct AiState {
    /// The list has been looked at at least once.
    scanned: bool,
    rows: Vec<(AiApp, Row)>,
    /// Apps whose last connect failed, kept across re-checks until one works.
    failed: Vec<AiApp>,
    /// Background work is running; the buttons wait for it.
    busy: bool,
    /// A short message for the line under the tiles.
    notice: Option<String>,
}

/// Background work on the AI agents switch and the AI apps.
#[derive(Clone, Debug)]
enum Job {
    /// At start: keep the list in step with where the apps are; on the first run also connect
    /// Claude, otherwise point entries left by another copy of CraftDeck at this one.
    Startup { on: bool, first_run: bool },
    SwitchOn,
    SwitchOff,
    Connect(AiApp),
    Disconnect(AiApp),
}

pub struct CraftDeck {
    settings: Settings,
    ai: Arc<Mutex<AiState>>,
    found: [Option<PathBuf>; 3],
    versions: Arc<Mutex<[Version; 3]>>,
    updater: Updater,
    logo: TextureHandle,
    icons: [TextureHandle; 3],
    /// A short message under the tiles; stays until the next click.
    notice: Option<String>,
    applied_theme: Option<Theme>,
    /// When the person last touched the window, and whether memory was handed back since.
    last_input: std::time::Instant,
    trimmed: bool,
}

fn texture(ctx: &egui::Context, name: &str, png: &[u8]) -> TextureHandle {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    ctx.load_texture(name, color, TextureOptions::LINEAR)
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("Manrope".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Manrope-Regular.ttf"))));
    fonts.font_data.insert("Manrope Bold".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Manrope-Bold.ttf"))));
    let fallbacks = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(p) = fonts.families.get_mut(&FontFamily::Proportional) {
        p.insert(0, "Manrope".into());
    }
    let mut bold = vec!["Manrope Bold".to_string()];
    bold.extend(fallbacks);
    fonts.families.insert(FontFamily::Name(BOLD.into()), bold);
    ctx.set_fonts(fonts);
}

impl CraftDeck {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        install_fonts(ctx);
        let first_run = Settings::first_run();
        let settings = Settings::load();
        let found = apps::find_all();
        if first_run {
            // Saved now, so the first-run steps happen once.
            let _ = settings.save();
        }
        let ai = Arc::new(Mutex::new(AiState { busy: true, ..AiState::default() }));
        run_job(ctx, &ai, &found, Job::Startup { on: settings.ai_agents, first_run });
        let versions = Arc::new(Mutex::new(std::array::from_fn(|i| if found[i].is_some() { Version::Checking } else { Version::Unknown })));
        {
            let found = found.clone();
            let versions = Arc::clone(&versions);
            let ctx = ctx.clone();
            let _ = std::thread::Builder::new().name("versions".into()).spawn(move || {
                for (i, exe) in found.iter().enumerate() {
                    let Some(exe) = exe else { continue };
                    let v = platform::file_version(exe).map_or(Version::Unknown, Version::Known);
                    if let Ok(mut all) = versions.lock() {
                        all[i] = v;
                    }
                }
                ctx.request_repaint();
            });
        }
        let updater = Updater::start(ctx, settings.last_update_check);
        Self {
            settings,
            ai,
            found,
            versions,
            updater,
            logo: texture(ctx, "craftdeck", include_bytes!("../assets/craftdeck.png")),
            icons: [
                texture(ctx, "sketchdeck", include_bytes!("../assets/sketchdeck.png")),
                texture(ctx, "framedeck", include_bytes!("../assets/framedeck.png")),
                texture(ctx, "motiondeck", include_bytes!("../assets/motiondeck.png")),
            ],
            notice: None,
            applied_theme: None,
            last_input: std::time::Instant::now(),
            trimmed: false,
        }
    }

    fn save(&mut self) {
        if self.settings.save().is_err() {
            self.notice = Some("Your choice couldn't be saved. It will be back to how it was next time.".into());
        }
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        if self.applied_theme == Some(self.settings.theme) {
            return;
        }
        self.applied_theme = Some(self.settings.theme);
        let p = Palette::of(self.settings.theme);
        let (theme, mut v) = match self.settings.theme {
            Theme::Light => (egui::Theme::Light, egui::Visuals::light()),
            Theme::Dark => (egui::Theme::Dark, egui::Visuals::dark()),
        };
        v.panel_fill = p.bg;
        v.window_fill = p.card;
        v.extreme_bg_color = p.card;
        v.faint_bg_color = p.card;
        v.override_text_color = Some(p.text);
        v.selection.bg_fill = p.yellow;
        v.selection.stroke = Stroke::new(1.0, p.text);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive] {
            w.corner_radius = CornerRadius::same(10);
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        v.widgets.inactive.weak_bg_fill = p.card;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
        ctx.set_theme(theme);
        ctx.set_visuals_of(theme, v);
        ctx.all_styles_mut(|s| {
            use egui::TextStyle::*;
            s.text_styles.insert(Heading, FontId::new(17.0, FontFamily::Name(BOLD.into())));
            s.text_styles.insert(Body, FontId::new(14.0, FontFamily::Proportional));
            s.text_styles.insert(Button, FontId::new(14.0, FontFamily::Proportional));
            s.text_styles.insert(Small, FontId::new(12.0, FontFamily::Proportional));
            s.spacing.item_spacing = vec2(10.0, 8.0);
            s.spacing.button_padding = vec2(14.0, 7.0);
            s.spacing.scroll = egui::style::ScrollStyle::floating();
        });
    }
}

/// How long without input before CraftDeck hands its unused memory back to Windows.
const IDLE_TRIM: std::time::Duration = std::time::Duration::from_secs(5);

impl eframe::App for CraftDeck {
    /// Hands unused memory back once per quiet spell: after 5 s with no input, or at once when
    /// the window is minimised or loses focus. One wake-up is booked per burst of input; none
    /// while idle.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let (changed, checked_at) = self.updater.take_news();
        if let Some(t) = checked_at {
            self.settings.last_update_check = t;
            let _ = self.settings.save();
        }
        if changed {
            // The installer is running: CraftDeck closes so its files can be replaced.
            if self.updater.snapshot().0 == Phase::Installing {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            // Showing the news takes memory: hand it back again after the next quiet spell.
            self.last_input = std::time::Instant::now();
            self.trimmed = false;
            ctx.request_repaint_after(IDLE_TRIM);
        }
        let (input, away) = ctx.input(|i| {
            let v = i.viewport();
            let input = i.events.iter().any(|e| !matches!(e, egui::Event::WindowFocused(false)))
                || i.pointer.is_moving()
                || i.pointer.any_down();
            (input, v.minimized == Some(true) || v.focused == Some(false))
        });
        if input && !away {
            self.last_input = std::time::Instant::now();
            self.trimmed = false;
            ctx.request_repaint_after(IDLE_TRIM);
            return;
        }
        if self.trimmed {
            return;
        }
        let quiet = self.last_input.elapsed();
        if away || quiet >= IDLE_TRIM {
            self.trimmed = true;
            platform::trim_memory();
        } else {
            ctx.request_repaint_after(IDLE_TRIM - quiet);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_theme(&ctx);
        let p = Palette::of(self.settings.theme);
        if let Some(n) = self.ai.lock().ok().and_then(|mut a| a.notice.take()) {
            self.notice = Some(n);
        }
        egui::CentralPanel::default().frame(Frame::new().fill(p.bg).inner_margin(Margin::symmetric(28, 20))).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                self.header(ui, &p);
                ui.add_space(18.0);
                self.tiles(ui, &p);
                // One line kept for a short message, so nothing below jumps when it shows.
                ui.add_space(4.0);
                ui.label(RichText::new(self.notice.as_deref().unwrap_or(" ")).color(p.muted));
                ui.add_space(4.0);
                self.lower(ui, &p);
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(format!("CraftDeck {} · by 91Ninjas", update::display_version())).size(12.0).color(p.faint));
                });
            });
        });
    }
}

impl CraftDeck {
    fn header(&self, ui: &mut Ui, p: &Palette) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
        let painter = ui.painter_at(rect);
        let logo = Rect::from_min_size(rect.min + vec2(0.0, 2.0), Vec2::splat(52.0));
        painter.image(self.logo.id(), logo, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        let title_font = FontId::new(30.0, FontFamily::Name(BOLD.into()));
        let galley = painter.layout_no_wrap("CraftDeck".into(), title_font, p.text);
        let text_pos = pos2(logo.right() + 16.0, rect.top() + 1.0);
        let size = galley.size();
        if self.settings.theme == Theme::Dark {
            // Dark theme: cream name with a small yellow dot after it, and a thin edge around the logo.
            painter.rect_stroke(logo, CornerRadius::same(12), Stroke::new(1.0, p.border), StrokeKind::Outside);
            let baseline = text_pos.y + galley
                .rows
                .first()
                .and_then(|r| r.row.glyphs.first().map(|g| r.pos.y + g.pos.y))
                .unwrap_or(size.y * 0.78);
            painter.circle_filled(pos2(text_pos.x + size.x + 4.0 + 5.0, baseline - 5.0), 5.0, p.yellow);
        } else {
            // Light theme: the highlighter swipe behind the lower half of the name.
            let swipe = Rect::from_min_max(pos2(text_pos.x - 4.0, text_pos.y + size.y * 0.52), pos2(text_pos.x + size.x + 6.0, text_pos.y + size.y * 0.92));
            painter.rect_filled(swipe, CornerRadius::same(3), p.yellow);
        }
        painter.galley(text_pos, galley, p.text);
        painter.text(
            pos2(text_pos.x, text_pos.y + size.y + 2.0),
            Align2::LEFT_TOP,
            "Your design apps, all in one place.",
            FontId::proportional(13.0),
            p.muted,
        );
    }

    fn tiles(&mut self, ui: &mut Ui, p: &Palette) {
        let gap = 16.0;
        let w = ((ui.available_width() - 2.0 * gap) / 3.0).floor();
        let h = 184.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in 0..APPS.len() {
                let app = &APPS[i];
                let installed = self.found[i].is_some();
                let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                let hovered = resp.hovered();
                let painter = ui.painter_at(rect.expand(2.0));
                let (fill, stroke) = if hovered && installed {
                    (p.card_hover, Stroke::new(1.5, p.text))
                } else {
                    (p.card, Stroke::new(1.0, p.border))
                };
                painter.rect(rect, CornerRadius::same(18), fill, stroke, StrokeKind::Inside);

                let icon = Rect::from_center_size(pos2(rect.center().x, rect.top() + 50.0), Vec2::splat(68.0));
                let tint = if installed { Color32::WHITE } else { Color32::from_white_alpha(90) };
                painter.image(self.icons[i].id(), icon, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);

                let (name_c, desc_c) = if installed { (p.text, p.muted) } else { (p.faint, p.faint) };
                painter.text(pos2(rect.center().x, icon.bottom() + 10.0), Align2::CENTER_TOP, app.name, FontId::new(18.0, FontFamily::Name(BOLD.into())), name_c);
                let desc = painter.layout(app.description.into(), FontId::proportional(13.0), desc_c, w - 32.0);
                let desc_pos = pos2(rect.center().x - desc.size().x / 2.0, icon.bottom() + 35.0);
                painter.galley(desc_pos, desc, desc_c);

                // The small label at the bottom: "Open" or "Not installed".
                let (label, pill_fill, pill_text) = if installed {
                    ("Open", if hovered { p.orange } else { Color32::TRANSPARENT }, if hovered { Color32::from_rgb(0x13, 0x0E, 0x00) } else { p.text })
                } else {
                    ("Not installed", Color32::TRANSPARENT, p.faint)
                };
                let font = FontId::new(13.0, FontFamily::Name(BOLD.into()));
                let g = painter.layout_no_wrap(label.into(), font, pill_text);
                let pill = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 22.0), g.size() + vec2(26.0, 10.0));
                let pill_stroke = if installed && !hovered { Stroke::new(1.0, p.text) } else if installed { Stroke::NONE } else { Stroke::new(1.0, p.border) };
                painter.rect(pill, CornerRadius::same(255), pill_fill, pill_stroke, StrokeKind::Inside);
                painter.galley(pill.center() - g.size() / 2.0, g, pill_text);

                let resp = if installed { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
                if resp.clicked() {
                    self.notice = Some(match &self.found[i] {
                        Some(exe) => match apps::launch(exe) {
                            Ok(()) => format!("Opening {}…", app.name),
                            Err(_) => format!("{} couldn't open. Please try again.", app.name),
                        },
                        None => format!("{} isn't on this computer yet. Ask your team lead to install it.", app.name),
                    });
                }
            }
        });
    }

    fn lower(&mut self, ui: &mut Ui, p: &Palette) {
        let gap = 16.0;
        let w = ((ui.available_width() - gap) / 2.0).floor();
        let h = 332.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                card(ui, p, w, h, |ui| self.agents(ui, p));
            });
            ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                card(ui, p, w, h, |ui| {
                    self.settings_section(ui, p);
                    ui.add_space(12.0);
                    self.updates(ui, p);
                });
            });
        });
    }

    fn start_job(&mut self, ctx: &egui::Context, job: Job) {
        run_job(ctx, &self.ai, &self.found, job);
    }

    fn agents(&mut self, ui: &mut Ui, p: &Palette) {
        let ctx = ui.ctx().clone();
        let (rows, scanned, busy) = match self.ai.lock() {
            Ok(a) => (a.rows.clone(), a.scanned, a.busy),
            Err(_) => (Vec::new(), true, false),
        };
        ui.label(RichText::new("AI agents").text_style(egui::TextStyle::Heading));
        let mut on = self.settings.ai_agents;
        if switch_row(ui, p, "Let AI agents work in your apps", &mut on) && !busy {
            self.settings.ai_agents = on;
            self.save();
            self.start_job(&ctx, if on { Job::SwitchOn } else { Job::SwitchOff });
        }
        let line = if self.settings.ai_agents {
            "AI helpers like Claude can open and edit your work in SketchDeck, FrameDeck and MotionDeck."
        } else {
            "Turned off. AI helpers can't reach your apps."
        };
        ui.label(RichText::new(line).size(12.0).color(p.muted));
        if !self.settings.ai_agents {
            return;
        }
        ui.add_space(6.0);
        ui.label(RichText::new("AI apps on this computer").size(13.0).family(FontFamily::Name(BOLD.into())).color(p.text));
        if !scanned {
            ui.label(RichText::new("Looking for AI apps…").size(12.0).color(p.faint));
            return;
        }
        if rows.is_empty() {
            ui.label(RichText::new("No AI apps found on this computer yet.").size(12.0).color(p.faint));
            return;
        }
        egui::ScrollArea::vertical().id_salt("ai-apps").auto_shrink([false, true]).max_height(ui.available_height()).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (app, row) in rows {
                if let Some(job) = ai_row(ui, p, app, row, busy) {
                    self.start_job(&ctx, job);
                }
            }
        });
    }

    fn settings_section(&mut self, ui: &mut Ui, p: &Palette) {
        ui.label(RichText::new("Settings").text_style(egui::TextStyle::Heading));
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 30.0), Layout::left_to_right(Align::Center), |ui| {
            ui.label("Theme");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut theme = self.settings.theme;
                if segmented(ui, p, &mut theme) {
                    self.settings.theme = theme;
                    self.save();
                }
            });
        });
        let mut start = self.settings.start_with_windows;
        if switch_row(ui, p, "Start CraftDeck when Windows starts", &mut start) {
            let result = std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| platform::set_start_with_windows(start, &exe));
            match result {
                Ok(()) => {
                    self.settings.start_with_windows = start;
                    self.save();
                }
                Err(_) => self.notice = Some("Windows didn't allow that change. Please try again.".into()),
            }
        }
    }

    fn updates(&mut self, ui: &mut Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Updates").text_style(egui::TextStyle::Heading));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let this = match update::built_version() {
                    Some(v) => format!("CraftDeck {v}"),
                    None => "Development build".to_string(),
                };
                ui.label(RichText::new(this).size(12.0).color(p.faint));
            });
        });
        let versions = self.versions.lock().map(|v| v.clone()).unwrap_or_default();
        for i in 0..APPS.len() {
            let installed = self.found[i].is_some();
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                let tint = if installed { Color32::WHITE } else { Color32::from_white_alpha(90) };
                ui.painter().image(self.icons[i].id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
                ui.label(RichText::new(APPS[i].name).color(if installed { p.text } else { p.faint }));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let text = match (&versions[i], installed) {
                        (_, false) => "Not installed".to_string(),
                        (Version::Known(v), true) => format!("Version {v}"),
                        (Version::Checking, true) => "Checking…".to_string(),
                        (Version::Unknown, true) => "Installed".to_string(),
                    };
                    ui.label(RichText::new(text).color(if installed { p.muted } else { p.faint }));
                });
            });
        }
        ui.add_space(6.0);
        self.update_status(ui, p);
    }

    /// One plain line about updates, a progress bar while downloading, and the one button that fits.
    fn update_status(&mut self, ui: &mut Ui, p: &Palette) {
        enum Click {
            Check,
            Update,
        }
        let (phase, done, total) = self.updater.snapshot();
        let check = Some(("Check for updates", true, Click::Check));
        let update_now = Some(("Update now", true, Click::Update));
        let (line, color, button) = match &phase {
            Phase::Dev => ("Updates are off in a development build.".to_string(), p.faint, None),
            Phase::Idle => (String::new(), p.muted, check),
            Phase::Checking => ("Checking for updates…".to_string(), p.muted, Some(("Check for updates", false, Click::Check))),
            Phase::UpToDate(v) => (format!("You're up to date ({v})"), p.green, check),
            Phase::Available(r) => (format!("Update available: CraftDeck {}", r.version), p.text, update_now),
            Phase::CheckFailed => ("Couldn't check for updates — try again".to_string(), p.muted, check),
            Phase::AppsOpen(_, names) => (format!("Save your work and close {} first, then click Update now.", update::names_text(names)), p.text, update_now),
            Phase::CantUpdate => ("This copy can't update itself.".to_string(), p.muted, None),
            Phase::Downloading(r) => {
                let pct = if total > 0 { (done.saturating_mul(100) / total).min(100) } else { 0 };
                (format!("Downloading CraftDeck {}… {pct}%", r.version), p.muted, None)
            }
            Phase::DownloadFailed(_) => ("The update couldn't be downloaded — try again".to_string(), p.muted, update_now),
            Phase::Installing => ("Installing the update. CraftDeck will open again by itself.".to_string(), p.muted, None),
            Phase::InstallerOpened => ("Follow the installer, then reopen CraftDeck.".to_string(), p.text, None),
        };
        if !line.is_empty() {
            ui.label(RichText::new(line).size(12.5).color(color));
        }
        if matches!(phase, Phase::Downloading(_)) {
            let frac = if total > 0 { (done as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
            ui.add(egui::ProgressBar::new(frac).desired_height(8.0).fill(p.orange).corner_radius(CornerRadius::same(255)));
        }
        if let Some((label, enabled, click)) = button
            && pill_button(ui, p, label, enabled).clicked()
        {
            let ctx = ui.ctx().clone();
            match click {
                Click::Check => self.updater.check(&ctx, None),
                Click::Update => self.updater.update_now(&ctx, &self.found),
            }
        }
    }
}

/// One AI app: its name, a dot and a word for its status, and Connect or Disconnect. Returns the
/// work to start when the button was clicked.
fn ai_row(ui: &mut Ui, p: &Palette, app: AiApp, row: Row, busy: bool) -> Option<Job> {
    let mut job = None;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 28.0), Layout::left_to_right(Align::Center), |ui| {
        ui.label(RichText::new(app.label()).color(p.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (button, next) = match row {
                Row::Connected => (Some("Disconnect"), Some(Job::Disconnect(app))),
                Row::NotConnected | Row::Failed => (Some("Connect"), Some(Job::Connect(app))),
                Row::Working => (None, None),
            };
            if let Some(label) = button {
                if pill_button(ui, p, label, !busy).clicked() {
                    job = next;
                }
            }
            let (dot, text, color) = match row {
                Row::Connected => (p.green, "Connected", p.muted),
                Row::NotConnected => (p.faint, "Not connected", p.muted),
                Row::Failed => (p.orange, "Couldn't connect — try again", p.muted),
                Row::Working => (p.yellow, "One moment…", p.faint),
            };
            ui.label(RichText::new(text).size(12.0).color(color));
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, dot);
        });
    });
    job
}

/// A small outlined pill button, like the tiles' "Open".
fn pill_button(ui: &mut Ui, p: &Palette, label: &str, enabled: bool) -> egui::Response {
    let font = FontId::new(12.5, FontFamily::Name(BOLD.into()));
    let g = ui.painter().layout_no_wrap(label.into(), font, p.text);
    // One width for every button, so the words beside them line up.
    let size = vec2((g.size().x + 22.0).max(92.0), g.size().y + 10.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let (fill, text, stroke) = if !enabled {
        (Color32::TRANSPARENT, p.faint, Stroke::new(1.0, p.border))
    } else if hovered {
        (p.orange, Color32::from_rgb(0x13, 0x0E, 0x00), Stroke::NONE)
    } else {
        (Color32::TRANSPARENT, p.text, Stroke::new(1.0, p.text))
    };
    ui.painter().rect(rect, CornerRadius::same(255), fill, stroke, StrokeKind::Inside);
    let g = ui.painter().layout_no_wrap(label.into(), FontId::new(12.5, FontFamily::Name(BOLD.into())), text);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, text);
    if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// Runs `job` on its own thread, then checks every AI app again; the screen is told when done.
/// Nothing here waits on the screen, and nothing runs while idle.
fn run_job(ctx: &egui::Context, ai: &Arc<Mutex<AiState>>, found: &[Option<PathBuf>; 3], job: Job) {
    if let Ok(mut a) = ai.lock() {
        a.busy = true;
        if let Job::Connect(app) | Job::Disconnect(app) = job {
            for (x, r) in a.rows.iter_mut() {
                if *x == app {
                    *r = Row::Working;
                }
            }
        }
    }
    ctx.request_repaint();
    let (ctx, ai, found) = (ctx.clone(), Arc::clone(ai), found.clone());
    let _ = std::thread::Builder::new().name("ai-apps".into()).spawn(move || {
        let server = std::env::current_exe().ok().map(|e| Server::craftdeck(&e));
        let mut failed: Vec<AiApp> = Vec::new();
        let mut ok: Vec<AiApp> = Vec::new();
        let mut notice: Option<String> = None;
        let switch = |on: bool| agents::apply(on, &found).is_ok();
        match (&job, &server) {
            (Job::Startup { on: true, first_run }, Some(server)) => {
                let _ = switch(true);
                let errs = if *first_run { assistants::connect_defaults(server) } else { assistants::refresh(server) };
                failed.extend(errs.into_iter().map(|(a, _)| a));
            }
            (Job::SwitchOn, Some(server)) => {
                if !switch(true) {
                    notice = Some("That couldn't be changed right now. Please try again.".into());
                }
                failed.extend(assistants::connect_defaults(server).into_iter().map(|(a, _)| a));
                ok.extend(AiApp::ALL);
            }
            (Job::SwitchOff, _) => {
                let left = assistants::disconnect_all();
                if !switch(false) || !left.is_empty() {
                    notice = Some("Some AI apps couldn't be disconnected. Please try again.".into());
                }
                ok.extend(AiApp::ALL);
            }
            (Job::Connect(app), Some(server)) => match app.connect(server) {
                Ok(()) => {
                    ok.push(*app);
                    if *app != AiApp::ClaudeCode {
                        notice = Some(format!("{0} is connected. If {0} is open, close it and open it again to start.", app.label()));
                    }
                }
                Err(_) => failed.push(*app),
            },
            (Job::Disconnect(app), _) => {
                if app.disconnect().is_err() {
                    notice = Some(format!("{} couldn't be disconnected. Please try again.", app.label()));
                }
            }
            _ => {}
        }
        let found_now = assistants::scan();
        if let Ok(mut a) = ai.lock() {
            a.failed.retain(|x| !ok.contains(x));
            for f in failed {
                if !a.failed.contains(&f) {
                    a.failed.push(f);
                }
            }
            let failed = a.failed.clone();
            a.rows = found_now
                .into_iter()
                .map(|(app, s)| {
                    let row = match s {
                        Status::Connected => Row::Connected,
                        _ if failed.contains(&app) => Row::Failed,
                        _ => Row::NotConnected,
                    };
                    (app, row)
                })
                .collect();
            a.scanned = true;
            a.busy = false;
            if notice.is_some() {
                a.notice = notice;
            }
        }
        ctx.request_repaint();
    });
}

/// A rounded card of a fixed size.
fn card(ui: &mut Ui, p: &Palette, w: f32, h: f32, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(w - 38.0);
            ui.set_min_height(h - 36.0);
            add(ui);
        });
}

/// A label with an on/off switch at the right. Returns `true` when the person flipped it.
fn switch_row(ui: &mut Ui, p: &Palette, label: &str, on: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            if resp.clicked() {
                *on = !*on;
                changed = true;
            }
            let painter = ui.painter();
            let fill = if *on { p.switch_on } else { p.switch_off };
            painter.rect_filled(rect, CornerRadius::same(255), fill);
            if resp.hovered() {
                painter.rect_stroke(rect.expand(2.0), CornerRadius::same(255), Stroke::new(2.0, p.yellow), StrokeKind::Outside);
            }
            let x = if *on { rect.right() - 12.0 } else { rect.left() + 12.0 };
            let knob = if *on { p.switch_knob_on } else { Color32::WHITE };
            painter.circle_filled(pos2(x, rect.center().y), 9.0, knob);
        });
    });
    changed
}

/// Light | Dark. Returns `true` when the person picked the other one.
fn segmented(ui: &mut Ui, p: &Palette, theme: &mut Theme) -> bool {
    let mut changed = false;
    let (rect, _) = ui.allocate_exact_size(vec2(140.0, 30.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(255), p.bg, Stroke::new(1.0, p.border), StrokeKind::Inside);
    for (k, (t, label)) in [(Theme::Light, "Light"), (Theme::Dark, "Dark")].into_iter().enumerate() {
        let half = Rect::from_min_size(pos2(rect.left() + k as f32 * rect.width() / 2.0, rect.top()), vec2(rect.width() / 2.0, rect.height())).shrink(3.0);
        let resp = ui.interact(half, ui.scope_id().with(("theme", k)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let selected = *theme == t;
        if selected {
            ui.painter().rect_filled(half, CornerRadius::same(255), p.yellow);
        } else if resp.hovered() {
            ui.painter().rect_filled(half, CornerRadius::same(255), p.card_hover);
        }
        let color = if selected { Color32::from_rgb(0x13, 0x0E, 0x00) } else { p.text };
        ui.painter().text(half.center(), Align2::CENTER_CENTER, label, FontId::new(13.0, FontFamily::Name(BOLD.into())), color);
        if resp.clicked() && !selected {
            *theme = t;
            changed = true;
        }
    }
    changed
}
