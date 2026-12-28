//! `--shots <folder> [scene…]`: draws screens without anyone at the computer and saves them as PNG.
//!
//! A scene may be followed by steps, so that clicks and hovers can be checked too:
//! `home@move:100:60,wait:0.7` or `server@menu:120:300` or `login@click:300:200,type:abc`.
//!
//! With `--server`, the scene `live` goes on with one session: `live@login,wait:2,save:home,click:60:20,save:profile`.
//!
//! `--film` does the same in a window that can be seen, for what other programs draw in it: `snap:<name>` saves the window with its
//! video, `size:900:650` changes its size, `mouse:300:200` and `wheel:300:200:-50` are clicks and turns that go through the system.
//! Videos make no sound here.
//!
//! `app:<name>` draws what a picture of the desktop App shows, at 100% like those pictures; `app` alone draws all of them.
//! `cargo run --example compare` puts both side by side.
//!
//! `login` takes `account:password` from the variable `RICECALL_LOGIN`, so that no command line shows it.

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use eframe::egui::{self, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Ui, Vec2, ViewportCommand, pos2, vec2};

use crate::{
    app::{self, App, Screen},
    fonts,
    net::http::Address,
    popups::{DialogKind, Popup},
    views,
    voice::{Hardware, Pretend, Voice, devices},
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
    if !screen.is_auth() && app.store.server.is_none() {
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

/// The pictures of the App and the scenes with the same content.
const OF_APP: &[(&str, &str)] = &[
    ("auth-login", "login"),
    ("auth-login-filled", "login@fill:login/account:qa_user_03,fill:login/password:abcdefgh"),
    ("auth-login-loading", "logging-in"),
    ("auth-register", "register"),
    ("auth-register-errors", "register@fill:register/account:a,fill:register/password:a,fill:register/confirm:b,fill:register/email:x,used:5"),
    ("auth-register-valid", "register@fill:register/account:new_user_1,fill:register/password:abcdefgh1,fill:register/confirm:abcdefgh1,fill:register/email:new@example.com,fill:register/name:Newname,used:5"),
    ("auth-environment", "change-environment"),
    ("main-home", "home"),
    ("main-personal", "personal"),
    ("main-search", "home@found,part:63:78:220:212"),
    ("main-friend", "friends"),
    ("main-friend-selected", "friends@click:150:285,move:-1:-1"),
    ("main-friend-signature", "friends@click:150:285,click:600:66,move:-1:-1"),
    ("main-channel", "server"),
    ("main-channel-3col", "server@set:channelUIMode:1"),
    ("main-channel-current", "server@window:tree-current:1"),
    ("float-menu-gear", "server@click:250:88,move:600:300,part:237:100:123:208"),
    ("float-menu-member", "server@menu:100:409,move:600:300,part:100:272:159:338"),
    ("float-voice", "server@click:300:594,move:600:200,part:278:435:210:136"),
    ("float-mic-key", "server@set:isVoiceActivated:0,click:801:594,move:600:200,part:567:402:240:180"),
    ("float-mic-auto", "server@set:isVoiceActivated:1,click:801:594,move:600:200,part:567:402:240:180"),
    ("float-emoji", "server@click:291:505,move:2:300,part:282:236:300:254"),
    ("float-notice", "server@notice,wait:1.5,part:556:359:334:196"),
    ("float-notice-page", "server@notice,wait:1.5"),
    ("float-notice-menu", "server@click:755:22,move:700:300,part:661:37:229:153"),
    ("float-badge", "server@move:146:457,wait:0.6,part:137:465:275:135"),
    ("float-tip", "server@favorite,part:322:275:256:70"),
    ("float-loading", "server@joining:12345678,part:296:256:308:108"),
    ("float-card", "server@move:100:409,wait:0.5,part:254:397:275:190"),
    ("float-card-badges", "server@move:100:457,wait:0.5,part:254:420:275:190"),
    ("float-card-vip", "server@move:100:481,wait:0.5,part:254:420:275:190"),
];

#[cfg_attr(not(all(feature = "video", target_os = "macos")), allow(dead_code))]
enum Native {
    Picture(String),
    Mouse(Pos2, Option<i32>),
}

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
    /// The name of the picture that is being taken.
    is_saving: Option<String>,
    /// The main window is shown although a popup is open.
    is_main: bool,
    /// The window can be seen. The mouse of the person at the computer goes through it, the one of the steps does not.
    is_film: bool,
    main_size: Vec2,
    /// What to do with the window of the system at the end of this frame.
    native: Vec<Native>,
    server: Option<Address>,
    /// Stands for the microphone and the speaker, so that pictures neither listen nor make a noise.
    sound: Arc<Pretend>,
    /// The window's pixels, once they have been read.
    picture: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    /// The scene ends when its picture is here; until then it has to be drawn.
    is_ending: bool,
    /// Only this part of the window is saved.
    part: Option<egui::Rect>,
}

pub fn run(folder: PathBuf, scenes: &[String], server: Option<Address>, is_film: bool) -> eframe::Result {
    let scenes: VecDeque<String> = scenes.iter().cloned().collect();
    std::fs::create_dir_all(&folder).expect("the folder for the pictures cannot be made");
    let options = eframe::NativeOptions {
        viewport: app::window_builder(app::AUTH_SIZE, true).with_title("RiceCall shots").with_active(false).with_visible(is_film).with_mouse_passthrough(is_film).with_icon(app::icon()).with_min_inner_size(vec2(100.0, 100.0)),
        renderer: eframe::Renderer::Glow,
        persist_window: false,
        ..Default::default()
    };
    let start = move |cc: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        fonts::install(&cc.egui_ctx);
        let app = App::new(&cc.egui_ctx);
        let all = || ALL.iter().copied().chain(Popup::names(&app)).map(str::to_owned).collect();
        let scenes = if scenes.is_empty() { all() } else { scenes };
        let of_app = OF_APP.iter().map(|(name, _)| format!("app:{name}"));
        let scenes = scenes.into_iter().flat_map(|scene| if scene == "app" { of_app.clone().collect() } else { vec![scene] }).collect();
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
            is_saving: None,
            is_main: false,
            is_film,
            main_size: app::MAIN_SIZE,
            native: Vec::new(),
            server,
            sound: Default::default(),
            picture: Default::default(),
            is_ending: false,
            part: None,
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
        let of_app = scene.strip_prefix("app:");
        let content = match of_app {
            Some(name) => OF_APP.iter().find(|(known, _)| *known == name).map_or("", |(_, content)| content),
            None => &scene,
        };
        ctx.set_zoom_factor(if of_app.is_some() { 1.0 / ctx.native_pixels_per_point().unwrap_or(1.0) } else { 1.0 });
        let (name, steps) = content.split_once('@').unwrap_or((content, ""));
        crate::theme::set(Default::default());
        crate::dom::style::clear_cache();
        crate::data::time::pretend(of_app.map(|_| crate::data::sample::NOW));
        self.app = App::new(ctx);
        if of_app.is_some() {
            self.app.store = crate::data::sample_store();
            self.app.remembered = Default::default();
            self.app.inputs.set("signature", self.app.store.user.signature.clone());
        }
        self.app.set_locale(ctx, "zh-TW");
        self.app.apply_settings(ctx, Default::default());
        self.app.videos.is_test = true;
        self.is_main = false;
        self.main_size = app::MAIN_SIZE;
        if let Some(server) = self.server.clone().filter(|_| name == "live") {
            self.app.use_service(server);
            self.app.voice = Voice::start(ctx, Hardware::Pretend(self.sound.clone()));
        } else if !prepare(&mut self.app, ctx, name) {
            eprintln!("unknown scene {name}");
            return;
        }
        if of_app.is_some() && matches!(name, "home" | "personal" | "friends") {
            self.app.store.server = None;
        }
        let title = if let Some(name) = of_app {
            name.to_owned()
        } else if name == "live" { "live".to_owned() } else { scene.replace([':', '@', ',', '/', ' ', '*'], "_") };
        self.current = Some((title, steps.split(',').filter(|step| !step.is_empty()).map(str::to_owned).collect()));
        self.part = None;
        self.pointer = pos2(-1.0, -1.0);
        self.events.push(Event::PointerGone);
        self.frames = 0;
    }

    fn wanted_size(&self) -> Vec2 {
        match self.app.popups().last() {
            Some((_, popup)) if !self.is_main => popup.size(),
            _ if self.app.screen.is_auth() => app::AUTH_SIZE,
            _ => self.main_size,
        }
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
            "fill" => self.app.inputs.set(parts[1], parts[2]),
            // As if the user had been in this field of the registration, or in the first few.
            "used" => crate::views::use_fields(&mut self.app, number(1) as usize),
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
            "login" => {
                let login = std::env::var("RICECALL_LOGIN").unwrap_or_default();
                let (account, password) = login.split_once(':').unwrap_or_default();
                self.app.inputs.set("login/account", account);
                self.app.inputs.set("login/password", password);
                self.app.log_in(ctx);
            }
            // The user says something for so many seconds.
            "say" => *self.sound.says.lock().unwrap() = devices::melody(number(1)),
            // Which window is seen: the front popup, or the main one behind it.
            "main" => self.is_main = true,
            "front" => self.is_main = false,
            "close" => self.app.close_popups(),
            // As if the connection had been lost some time ago.
            "offline" => self.app.offline_since = Some(now - 60.0),
            "save" => self.save_as(ctx, parts[1]),
            "snap" => self.native.push(Native::Picture(parts[1].to_owned())),
            "mouse" => self.native.push(Native::Mouse(pos2(number(1), number(2)), None)),
            "wheel" => self.native.push(Native::Mouse(pos2(number(1), number(2)), Some(number(3) as i32))),
            "size" => self.main_size = vec2(number(1), number(2)),
            // A number that the main window keeps, like which of two pages is shown.
            "window" => self.app.win().set(parts[1].to_owned().leak(), number(2) as i64),
            "part" => self.part = Some(egui::Rect::from_min_size(pos2(number(1), number(2)), vec2(number(3), number(4)))),
            "notice" => {
                let content = "維護通知\n第二行\n\n這是一段比較長的通知內容。這是一段比較長的通知內容。這是一段比較長的通知內容。\n\n[連結](https://example.com)";
                self.app.store.notices = vec![crate::data::Notice { id: 1, content: content.to_owned() }];
            }
            // What the App's picture of a search shows.
            "found" => {
                self.app.inputs.set("home/search", "2631");
                self.app.store.found = vec![91, 92, 93];
                self.app.store.servers.extend(crate::data::sample::found());
            }
            "favorite" => self.app.store.favorite_added_at = Some(crate::data::time::now_ms()),
            "joining" => {
                self.app.store.servers[0].display_id = parts[1].to_owned();
                self.app.joining = Some((self.app.store.servers[0].id, now + 60.0));
            }
            "note" => println!("{now:6.1} s  {}", parts[1..].join(":")),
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
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.app.say_goodbye();
    }

    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        // The person's own mouse and keyboard must not change the pictures.
        let events = std::mem::take(&mut self.events);
        if self.is_film {
            input.events.extend(events);
            return self.app.videos.add_events(input, ctx);
        }
        input.events = events;
        input.focused = true;
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        let image = self.picture.lock().unwrap().take();
        if let Some(image) = image
            && let Some(name) = self.is_saving.take()
        {
            self.save(&name, &image);
            if std::mem::take(&mut self.is_ending) {
                self.current = None;
            }
        }
        if self.current.is_none() {
            self.next_scene(&ctx);
            return;
        }
        let size = ui.max_rect().size();
        self.size = self.wanted_size();
        if (size - self.size).abs().max_elem() > 0.5 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.size));
            self.frames = 0;
        }
        self.app.now = ctx.input(|i| i.time);
        self.app.receive();
        self.app.tell_voice();
        let index = if self.is_main { 0 } else { self.app.popups().count() };
        self.app.main_size = if index > 0 { app::MAIN_SIZE } else { size };
        self.app.show(ui, index);
        if index == 0 {
            self.app.show_video(&ctx, frame);
        }
        for order in std::mem::take(&mut self.native) {
            #[cfg(all(feature = "video", target_os = "macos"))]
            match order {
                Native::Picture(name) => crate::native::picture(frame, &self.folder.join(name + ".png")),
                Native::Mouse(at, wheel) => crate::native::mouse(frame, at, wheel),
            }
            #[cfg(not(all(feature = "video", target_os = "macos")))]
            drop(order);
        }
        views::tick(&mut self.app, &ctx);
        self.frames += 1;
        // Layout and pictures settle within a few frames.
        if self.frames < 5 || self.app.now < self.wait_until || self.is_saving.is_some() {
            return;
        }
        self.frames = 0;
        let now = self.app.now;
        match self.current.as_mut().and_then(|(_, steps)| steps.pop_front()) {
            Some(step) => self.step(&ctx, &step, now),
            None => {
                let name = self.current.as_ref().map(|(name, _)| name.clone()).unwrap_or_default();
                self.is_ending = true;
                self.save_as(&ctx, &name);
            }
        }
    }
}

impl Shooter {
    fn save_as(&mut self, ctx: &Context, name: &str) {
        self.is_saving = Some(name.to_owned());
        let picture = self.picture.clone();
        ctx.request_screenshot(move |image| *picture.lock().unwrap() = Some(image));
    }

    fn save(&mut self, name: &str, image: &Arc<egui::ColorImage>) {
        let image = match self.part {
            Some(part) => Arc::new(image.region(&part, None)),
            None => image.clone(),
        };
        let bytes: Vec<u8> = image.pixels().iter().flat_map(|pixel| pixel.to_array()).collect();
        let [width, height] = image.resolution().map(|side| side as u32);
        let path = self.folder.join(format!("{name}.png"));
        match image::save_buffer(&path, &bytes, width, height, image::ColorType::Rgba8) {
            Ok(()) => println!("{}", path.display()),
            Err(error) => eprintln!("{}: {error}", path.display()),
        }
    }
}
