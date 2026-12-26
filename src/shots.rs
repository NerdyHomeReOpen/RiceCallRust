//! `--shots <folder> [scene…]`: draws screens without anyone at the computer and saves them as PNG.
//!
//! A scene may be followed by steps, so that clicks and hovers can be checked too:
//! `home@move:100:60,wait:0.7` or `server@menu:120:300` or `login@click:300:200,type:abc`.

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use eframe::egui::{self, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Ui, Vec2, ViewportCommand, pos2, vec2};

use crate::{
    app::{self, App, Screen},
    fonts,
    popups::{DialogKind, Popup},
    views,
};

/// What a scene shows: a screen of the main window or a popup.
fn prepare(app: &mut App, ctx: &Context, name: &str) -> bool {
    let screen = match name {
        "login" => Screen::Login,
        "logging-in" => Screen::LoggingIn,
        "register" => Screen::Register,
        "change-environment" => Screen::ChangeEnvironment,
        "home" | "personal" => Screen::Home,
        "friends" => Screen::Friends,
        _ => Screen::Server,
    };
    if !screen.is_auth() {
        app.store.join_server(1);
    }
    app.login_done_at = f64::MAX;
    app.go(ctx, screen);
    if name == "personal" {
        app.main_window_mut().set("home-personal", 1);
    }
    let popup = match name {
        "dialog" => Popup::dialog(DialogKind::Success, "message:send-friend-application-success"),
        "self" => Popup::UserInfo(app.store.user.id),
        "warning" => Popup::dialog(DialogKind::Warning, "message:send-friend-application-success"),
        _ => {
            let Some(popup) = Popup::by_name(name, app) else {
                return matches!(name, "login" | "logging-in" | "register" | "change-environment" | "home" | "personal" | "friends" | "server");
            };
            popup
        }
    };
    app.open(popup);
    true
}

/// Opens pages and popups by name, one after the other.
pub fn start(app: &mut App, ctx: &Context, names: &[String]) {
    for name in names {
        if !prepare(app, ctx, name) {
            eprintln!("unknown scene {name}");
        }
    }
}

const ALL: &[&str] = &["login", "logging-in", "register", "change-environment", "home", "personal", "friends", "server", "dialog", "warning", "self"];

struct Shooter {
    app: App,
    folder: PathBuf,
    scenes: VecDeque<String>,
    /// Name of the scene on screen and the steps that are left of it.
    current: Option<(String, VecDeque<String>)>,
    size: Vec2,
    frames: u32,
    wait_until: f64,
    pointer: Pos2,
    events: Vec<Event>,
    is_saving: bool,
    /// The window's pixels, once they have been read.
    picture: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
}

pub fn run(folder: PathBuf, scenes: &[String]) -> eframe::Result {
    let scenes: VecDeque<String> = scenes.iter().cloned().collect();
    std::fs::create_dir_all(&folder).expect("the folder for the pictures cannot be made");
    let options = eframe::NativeOptions {
        viewport: app::window_builder(app::AUTH_SIZE, true).with_title("RiceCall shots").with_active(false).with_visible(false).with_min_inner_size(vec2(100.0, 100.0)),
        renderer: eframe::Renderer::Glow,
        persist_window: false,
        ..Default::default()
    };
    let start = move |cc: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        fonts::install(&cc.egui_ctx);
        let app = App::new(&cc.egui_ctx);
        let all = || ALL.iter().copied().chain(Popup::names(&app)).map(str::to_owned).collect();
        let scenes = if scenes.is_empty() { all() } else { scenes };
        Ok(Box::new(Shooter {
            app,
            folder,
            scenes,
            current: None,
            size: app::AUTH_SIZE,
            frames: 0,
            wait_until: 0.0,
            pointer: pos2(-1.0, -1.0),
            events: Vec::new(),
            is_saving: false,
            picture: Default::default(),
        }))
    };
    eframe::run_native("RiceCall shots", options, Box::new(start))
}

impl Shooter {
    fn next_scene(&mut self, ctx: &Context) {
        let Some(scene) = self.scenes.pop_front() else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        let (name, steps) = scene.split_once('@').unwrap_or((&scene, ""));
        crate::theme::set(Default::default());
        crate::dom::style::clear_cache();
        self.app = App::new(ctx);
        self.app.set_locale(ctx, "zh-TW");
        self.app.apply_settings(ctx, Default::default());
        if !prepare(&mut self.app, ctx, name) {
            eprintln!("unknown scene {name}");
            return;
        }
        self.size = match self.app.popups().last() {
            Some((_, popup)) => popup.size(),
            None if self.app.screen.is_auth() => app::AUTH_SIZE,
            None => app::MAIN_SIZE,
        };
        self.current = Some((scene.replace([':', '@', ',', '/', ' ', '*'], "_"), steps.split(',').filter(|step| !step.is_empty()).map(str::to_owned).collect()));
        self.pointer = pos2(-1.0, -1.0);
        self.events.push(Event::PointerGone);
        self.frames = 0;
    }

    fn step(&mut self, ctx: &Context, step: &str, now: f64) {
        let parts: Vec<&str> = step.split(':').collect();
        let number = |index: usize| parts.get(index).and_then(|part| part.parse::<f32>().ok()).unwrap_or(0.0);
        let button = |pos: Pos2, button: PointerButton, pressed: bool| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
        match parts[0] {
            "move" | "click" | "double" | "menu" | "down" | "up" => {
                self.pointer = pos2(number(1), number(2));
                self.events.push(Event::PointerMoved(self.pointer));
                let which = if parts[0] == "menu" { PointerButton::Secondary } else { PointerButton::Primary };
                if matches!(parts[0], "click" | "double" | "menu" | "down") {
                    self.events.push(button(self.pointer, which, true));
                }
                if matches!(parts[0], "click" | "double" | "menu" | "up") {
                    self.events.push(button(self.pointer, which, false));
                }
                if parts[0] == "double" {
                    self.events.push(button(self.pointer, which, true));
                    self.events.push(button(self.pointer, which, false));
                }
            }
            "scroll" => self.events.push(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -number(1)),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            }),
            "type" => self.events.push(Event::Text(parts[1..].join(":"))),
            "key" => {
                if let Some(key) = Key::from_name(parts[1]) {
                    let shift = parts.get(2) == Some(&"shift");
                    let modifiers = Modifiers { shift, ..Modifiers::NONE };
                    self.events.push(Event::ModifiersChanged(modifiers));
                    for pressed in [true, false] {
                        self.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
                    }
                    self.events.push(Event::ModifiersChanged(Modifiers::NONE));
                }
            }
            "wait" => self.wait_until = now + f64::from(number(1)),
            "locale" => self.app.set_locale(ctx, parts[1]),
            "set" => {
                let mut settings = self.app.settings.clone();
                match parts[2].parse() {
                    Ok(value) => settings.set(parts[1], value),
                    Err(_) => settings.set_text(parts[1], parts[2]),
                }
                self.app.apply_settings(ctx, settings);
            }
            other => eprintln!("unknown step {other}"),
        }
    }
}

impl eframe::App for Shooter {
    fn raw_input_hook(&mut self, _ctx: &Context, input: &mut RawInput) {
        // The person's own mouse and keyboard must not change the pictures.
        input.events = std::mem::take(&mut self.events);
        input.focused = true;
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        if self.is_saving {
            let image = self.picture.lock().unwrap().take();
            if let Some(image) = image {
                self.save(&image);
            }
        }
        if self.current.is_none() {
            self.next_scene(&ctx);
            return;
        }
        let size = ui.max_rect().size();
        if (size - self.size).abs().max_elem() > 0.5 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.size));
            self.frames = 0;
        }
        self.app.now = ctx.input(|i| i.time);
        self.app.main_size = if self.app.popups().next().is_some() { app::MAIN_SIZE } else { size };
        let index = self.app.popups().count();
        self.app.show(ui, index);
        views::tick(&mut self.app, &ctx);
        self.frames += 1;
        // Layout and pictures settle within a few frames.
        if self.frames < 5 || self.app.now < self.wait_until || self.is_saving {
            return;
        }
        self.frames = 0;
        let now = self.app.now;
        match self.current.as_mut().and_then(|(_, steps)| steps.pop_front()) {
            Some(step) => self.step(&ctx, &step, now),
            None => {
                self.is_saving = true;
                let picture = self.picture.clone();
                ctx.request_screenshot(move |image| *picture.lock().unwrap() = Some(image));
            }
        }
    }
}

impl Shooter {
    fn save(&mut self, image: &Arc<egui::ColorImage>) {
        self.is_saving = false;
        let Some((name, _)) = self.current.take() else { return };
        let bytes: Vec<u8> = image.pixels().iter().flat_map(|pixel| pixel.to_array()).collect();
        let [width, height] = image.resolution().map(|side| side as u32);
        let path = self.folder.join(format!("{name}.png"));
        match image::save_buffer(&path, &bytes, width, height, image::ColorType::Rgba8) {
            Ok(()) => println!("{}", path.display()),
            Err(error) => eprintln!("{}: {error}", path.display()),
        }
    }
}
