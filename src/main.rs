//! RiceCall's desktop screens in pure Rust, with made-up data.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod assets;
mod audio;
mod data;
mod dom;
mod fonts;
mod i18n;
mod net;
mod popups;
mod shots;
mod storage;
mod text;
mod theme;
mod tray;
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
    let start = move |cc: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        fonts::install(&cc.egui_ctx);
        let mut app = app::App::new(&cc.egui_ctx);
        app.restore(&cc.egui_ctx);
        app.connect_system(&cc.egui_ctx);
        // `--start home systemSetting` opens that page and that popup.
        if let [command, scenes @ ..] = arguments.as_slice()
            && command == "--start"
        {
            shots::start(&mut app, &cc.egui_ctx, scenes);
        }
        Ok(Box::new(app))
    };
    eframe::run_native("RiceCall", options, Box::new(start))
}
