//! The icon beside the clock, with its menu.

pub use system::Tray;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request {
    Open,
    Logout,
    Exit,
}

#[cfg(any(windows, target_os = "macos"))]
mod system {
    use std::sync::{
        Arc,
        mpsc::{Receiver, channel},
    };

    use eframe::egui::Context;
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
        menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    };

    use super::Request;
    use crate::{assets, i18n};

    pub struct Tray {
        icon: TrayIcon,
        requests: Receiver<Request>,
        /// Whether the user is logged in, and the language: what the icon shows.
        shown: (bool, &'static str),
        title: String,
    }

    impl Tray {
        /// Needs the main thread and a running event loop.
        pub fn new(ctx: &Context) -> Option<Self> {
            let (sender, requests) = channel();
            let (menu_sender, menu_ctx) = (sender.clone(), ctx.clone());
            MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                let request = match event.id.as_ref() {
                    "logout" => Request::Logout,
                    "exit" => Request::Exit,
                    _ => Request::Open,
                };
                let _ = menu_sender.send(request);
                menu_ctx.request_repaint();
            })));
            let ctx = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |event| {
                // On macOS the menu opens with either button, like that of Electron.
                if !cfg!(target_os = "macos")
                    && let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event
                {
                    let _ = sender.send(Request::Open);
                    ctx.request_repaint();
                }
            }));
            let shown = (false, i18n::locale());
            let icon = TrayIconBuilder::new()
                .with_icon(picture(false)?)
                .with_menu(Box::new(menu(false)))
                .with_menu_on_left_click(cfg!(target_os = "macos"))
                .with_tooltip("RiceCall")
                .build();
            match icon {
                Ok(icon) => Some(Self { icon, requests, shown, title: String::new() }),
                Err(error) => {
                    eprintln!("no tray icon: {error}");
                    None
                }
            }
        }

        pub fn update(&mut self, is_logged_in: bool, title: &str) {
            if self.title != title {
                self.title = title.to_owned();
                let _ = self.icon.set_tooltip(Some(title));
            }
            let shown = (is_logged_in, i18n::locale());
            if shown != self.shown {
                self.shown = shown;
                let _ = self.icon.set_icon(picture(is_logged_in));
                self.icon.set_menu(Some(Box::new(menu(is_logged_in))));
            }
        }

        pub fn requests(&self) -> Vec<Request> {
            self.requests.try_iter().collect()
        }
    }

    fn picture(is_logged_in: bool) -> Option<Icon> {
        let pixels = assets::pixels(if is_logged_in { "tray/tray.png" } else { "tray/tray_gray.png" })?;
        let (width, height) = pixels.dimensions();
        Icon::from_rgba(pixels.into_raw(), width, height).ok()
    }

    fn menu(is_logged_in: bool) -> Menu {
        let item = |id: &str, is_enabled: bool| MenuItem::with_id(id, i18n::t(&format!("system:{id}")), is_enabled, None);
        let menu = Menu::new();
        let result = menu.append_items(&[&item("open-main-window", true), &PredefinedMenuItem::separator(), &item("logout", is_logged_in), &item("exit", true)]);
        if let Err(error) = result {
            eprintln!("the tray menu is incomplete: {error}");
        }
        menu
    }
}

/// Linux has no tray icon without GTK or a desktop service, so closing the window always ends the program there.
#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    use eframe::egui::Context;

    use super::Request;

    pub struct Tray(());

    impl Tray {
        pub fn new(_: &Context) -> Option<Self> {
            None
        }

        pub fn update(&mut self, _: bool, _: &str) {}

        pub fn requests(&self) -> Vec<Request> {
            Vec::new()
        }
    }
}
