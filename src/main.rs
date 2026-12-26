//! RiceCall's desktop screens in pure Rust, with made-up data.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod data;
mod dom;
mod fonts;
mod i18n;
mod popups;
mod shots;
mod theme;
mod views;

fn main() -> eframe::Result {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [command, folder, scenes @ ..] = arguments.as_slice()
        && command == "--shots"
    {
        return shots::run(folder.into(), scenes);
    }
    let options = eframe::NativeOptions {
        viewport: app::window_builder(app::AUTH_SIZE, false).with_title("RiceCall"),
        renderer: eframe::Renderer::Glow,
        centered: true,
        persist_window: false,
        ..Default::default()
    };
    let start = |cc: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        fonts::install(&cc.egui_ctx);
        Ok(Box::new(app::App::new(&cc.egui_ctx)))
    };
    eframe::run_native("RiceCall", options, Box::new(start))
}
