//! RiceCall's desktop screens in pure Rust, with made-up data or with a Main Service on this computer.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accounts;
mod actions;
mod app;
mod assets;
mod audio;
mod autostart;
mod clipboard;
mod data;
mod dom;
mod fonts;
mod i18n;
mod keys;
#[cfg(all(feature = "video", target_os = "macos"))]
mod native;
mod net;
mod place;
mod popups;
mod shots;
mod storage;
mod strikes;
mod taskbar;
mod text;
mod theme;
mod tray;
mod video;
mod views;
mod voice;

use net::http::Address;

const DEFAULT_SERVER: &str = "http://localhost:4500";

const HELP: &str = "\
RiceCall, a trial in Rust

  ricecall-rust                                      made-up data, no connection
  ricecall-rust --server [http://localhost:4500]     signs in to a Main Service on this computer
  ricecall-rust --profile=<name>                     another program beside the first one, with its own login and settings;
                                                     without it the second to run is \"2\"
  ricecall-rust --start <page> [popup]               opens a page and a popup, e.g. home systemSetting
  ricecall-rust [--server] --shots <folder> <scene>  saves pictures of scenes, see README.md
  ricecall-rust [--server] --film <folder> <scene>   the same in a window that can be seen";

fn main() -> eframe::Result {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--help" || argument == "-h") {
        println!("{HELP}");
        return Ok(());
    }
    // `--server` signs in to a Main Service on this computer; without it everything is made up.
    let address = match take_server(&mut arguments) {
        Ok(address) => address,
        Err(problem) => {
            eprintln!("{problem}");
            std::process::exit(2);
        }
    };
    if let [command, folder, scenes @ ..] = arguments.as_slice()
        && matches!(command.as_str(), "--shots" | "--film")
    {
        return shots::run(folder.into(), scenes, address, command == "--film");
    }
    let profile = take_profile(&mut arguments);
    if !storage::take_profile(profile) {
        eprintln!("RiceCall runs already.");
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: app::window_builder(app::AUTH_SIZE, false).with_title("RiceCall").with_icon(app::icon()),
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
        if let Some(address) = address {
            app.use_service(address);
            app.log_in_again(&cc.egui_ctx);
        }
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

/// Takes `--profile=name` out of the arguments. The name becomes a part of a folder's name.
fn take_profile(arguments: &mut Vec<String>) -> Option<String> {
    let at = arguments.iter().position(|argument| argument.starts_with("--profile="))?;
    let argument = arguments.remove(at);
    let name: String = argument["--profile=".len()..].chars().filter(|c| c.is_alphanumeric() || "-_".contains(*c)).collect();
    Some(if name == "default" { String::new() } else { name })
}

/// Takes `--server [address]` out of the arguments.
fn take_server(arguments: &mut Vec<String>) -> Result<Option<Address>, String> {
    let Some(at) = arguments.iter().position(|argument| argument == "--server") else { return Ok(None) };
    arguments.remove(at);
    let has_address = arguments.get(at).is_some_and(|argument| argument.contains("://"));
    let address = if has_address { arguments.remove(at) } else { DEFAULT_SERVER.to_owned() };
    Address::parse(&address).map(Some)
}
