//! CraftDeck: one small window that opens SketchDeck, FrameDeck and MotionDeck.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod apps;
mod assistants;
mod hub;
mod paths;
mod platform;
mod settings;
mod ui;
mod update;

/// This build's version: the release's (`CRAFTDECK_RELEASE`, set on tag builds), or `dev`.
pub const VERSION: &str = match option_env!("CRAFTDECK_RELEASE") {
    Some(v) => v,
    None => "dev",
};
pub const WINDOW_TITLE: &str = "CraftDeck";

fn main() -> std::process::ExitCode {
    // `craftdeck agent`: the AI connection an AI app starts. No window; stdin and stdout only.
    if std::env::args_os().nth(1).is_some_and(|a| a == "agent") {
        return hub::run();
    }
    // The testing sandbox may run beside a real CraftDeck.
    if paths::sandbox().is_none() && !platform::first_instance(WINDOW_TITLE) {
        return std::process::ExitCode::SUCCESS;
    }
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_app_id("craftdeck")
        .with_inner_size([900.0, 750.0])
        .with_min_inner_size([780.0, 560.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/craftdeck.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };
    let _ = eframe::run_native(WINDOW_TITLE, options, Box::new(|cc| Ok(Box::new(ui::CraftDeck::new(cc)))));
    std::process::ExitCode::SUCCESS
}
