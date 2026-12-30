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
    ("main-friend-signature", "friends@wait:1,click:150:285,click:600:66,move:-1:-1"),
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
    ("applyFriend", "friends@popup:applyFriend:33"),
    ("applyFriend-sent", "friends@pending:31,popup:applyFriend:31"),
    ("applyMember", "server@popup:applyMember:1012"),
    ("applyMember-sent", "server@applied:4,popup:applyMember:4"),
    ("approveFriend", "server@popup:approveFriend"),
    ("blockMember", "server@popup:blockMember:12"),
    ("blockMember-long", "server@popup:blockMember:11"),
    ("channelPassword", "server@popup:channelPassword:8"),
    ("createChannel", "server@popup:createChannel"),
    ("createFriendGroup", "server@popup:createFriendGroup"),
    ("dialogAlert", "server@dialog:0:confirm-kick-user-from-server:測試使用者"),
    ("dialogError", "server@dialog:1:confirm-kick-user-from-server:測試使用者"),
    ("dialogInfo", "server@dialog:2:confirm-kick-user-from-server:測試使用者"),
    ("dialogRemoveFriend", "server@dialog:0:confirm-delete-friend:測試好友"),
    ("dialogSuccess", "server@dialog:3:confirm-kick-user-from-server:測試使用者"),
    ("dialogWarning", "server@dialog:4:confirm-kick-user-from-server:測試使用者"),
    ("editChannelName", "server@popup:editChannelName:2"),
    ("editFriendGroupName", "server@popup:editFriendGroupName:1"),
    ("editFriendNote", "server@popup:editFriendNote:11"),
    ("editNickname", "server@popup:editNickname:11"),
    ("inviteFriend", "server@popup:inviteFriend:3"),
    ("inviteFriend-some", "server@popup:inviteFriend:3,click:80:130,click:80:160,move:-1:-1"),
    ("inviteFriend-empty", "server@popup:inviteFriend:3,no-friends"),
    ("inviteMember", "server@popup:inviteMember:33"),
    ("kickMemberFromChannel", "server@popup:kickMemberFromChannel:12"),
    ("kickMemberFromChannel-long", "server@popup:kickMemberFromChannel:11"),
    ("kickMemberFromChannel-other", "server@popup:kickMemberFromChannel:12,front-window:reason:4"),
    ("kickMemberFromServer", "server@popup:kickMemberFromServer:12"),
    ("kickMemberFromServer-long", "server@popup:kickMemberFromServer:11"),
    ("kickMemberFromServer-other", "server@popup:kickMemberFromServer:12,front-window:reason:4"),
    ("memberApplicationSetting", "server@popup:memberApplicationSetting:3"),
    ("membersOnlyServer", "server@popup:membersOnlyServer:4"),
    ("rtcDisconnect", "server@popup:rtcDisconnect"),
    ("aboutUs", "server@popup:aboutUs"),
    ("changeTheme", "server@popup:changeTheme"),
    ("changeTheme-palette", "server@popup:changeTheme,front-window:palette:1"),
    ("channelEvent", "server@events:5"),
    ("channelEvent-all", "server@events:5,front-window:all:1"),
    ("channelEvent-empty", "server@events:0"),
    ("editChannelOrder", "server@popup:editChannelOrder"),
    ("chatHistory", "server@history:15"),
    ("createServer", "server@popup:createServer"),
    ("createServer-2", "server@popup:createServer,click:239:217,move:-1:-1"),
    ("directMessage-friend", "server@talk:0"),
    ("directMessage-stranger", "server@talk:1"),
    ("directMessage-offline", "server@talk:2"),
    ("friendVerification", "server@requests:2,popup:friendVerification"),
    ("friendVerification-empty", "server@requests:0,popup:friendVerification"),
    ("imageCropper", "server@popup:imageCropper"),
    ("memberInvitation", "server@requests:2,popup:memberInvitation"),
    ("memberInvitation-empty", "server@requests:0,popup:memberInvitation"),
    ("userInfo", "server@profile:0"),
    ("userInfo-edit", "server@profile:0,click:389:275,move:-1:-1"),
    ("userInfo-hidden", "server@profile:2,front-window:tab:1"),
    ("userInfo-other", "server@profile:3"),
    ("userInfo-servers", "server@profile:1,front-window:tab:1"),
    ("sys-basic", "server@popup:systemSetting,front-window:tab:0"),
    ("sys-audio", "server@popup:systemSetting,front-window:tab:1"),
    ("sys-voice", "server@set:isVoiceActivated:0,popup:systemSetting,front-window:tab:2"),
    ("sys-privacy", "server@popup:systemSetting,front-window:tab:3"),
    ("sys-hotkey", "server@popup:systemSetting,front-window:tab:4"),
    ("sys-file", "server@popup:systemSetting,front-window:tab:5"),
    ("sys-sound", "server@popup:systemSetting,front-window:tab:6"),
    ("sys-update", "server@popup:systemSetting,front-window:tab:9"),
    ("sys-voice-auto", "server@set:isVoiceActivated:1,popup:systemSetting,front-window:tab:2"),
    ("srv-info", "server@crowd:0,popup:serverSetting:3,front-window:tab:0"),
    ("srv-announcement", "server@crowd:0,popup:serverSetting:3,front-window:tab:1"),
    ("srv-members", "server@crowd:0,popup:serverSetting:3,front-window:tab:2"),
    ("srv-access", "server@crowd:0,popup:serverSetting:3,front-window:tab:3"),
    ("srv-applications", "server@crowd:0,popup:serverSetting:3,front-window:tab:4"),
    ("srv-blacklist", "server@crowd:0,popup:serverSetting:3,front-window:tab:5"),
    ("chn-info", "server@crowd:1,popup:channelSetting:2,front-window:tab:0"),
    ("chn-announcement", "server@crowd:1,popup:channelSetting:2,front-window:tab:1"),
    ("chn-access", "server@crowd:1,popup:channelSetting:2,front-window:tab:2"),
    ("chn-speaking", "server@crowd:1,popup:channelSetting:2,front-window:tab:3"),
    ("chn-text", "server@crowd:1,popup:channelSetting:2,front-window:tab:4"),
    ("chn-moderators", "server@crowd:1,popup:channelSetting:2,front-window:tab:5"),
    ("chn-blacklist", "server@crowd:1,popup:channelSetting:2,front-window:tab:6"),
    ("searchUser", "server@popup:searchUser"),
    ("searchUser-error", "server@popup:searchUser,click:100:90,type:no_such_user_9,click:100:180,move:-1:-1,front-window:error:1"),
    ("serverApp", "server@popup:serverApp"),
    ("serverBroadcast", "server@popup:serverBroadcast:2"),
    ("serverAnnouncement", "server@announcement,popup:serverAnnouncement"),
    ("appUpdate-checking", "home@popup:appUpdate:0"),
    ("appUpdate-downloading", "home@popup:appUpdate:1"),
    ("appUpdate-installing", "home@popup:appUpdate:2"),
    ("appUpdate-failed", "home@popup:appUpdate:3"),
    ("appUpdate-failed-minor", "home@popup:appUpdate:4"),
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
        if of_app.is_some() {
            self.app.settings.set_text("recordSavePath", "");
        }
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
                self.app.store.found = crate::data::Found { query: "2631".into(), exact: Some(91), own: Vec::new(), others: vec![92, 93] };
                self.app.store.servers.extend(crate::data::sample::found());
            }
            "favorite" => self.app.store.favorite_added_at = Some(crate::data::time::now_ms()),
            "joining" => {
                self.app.store.servers[0].display_id = parts[1].to_owned();
                self.app.joining = Some((self.app.store.servers[0].id, now + 60.0));
            }
            // A popup by its name in the App, about this person, voice group or channel.
            "popup" => {
                if let Some(popup) = Popup::by_name(parts[1], &self.app) {
                    let popup = if parts.len() > 2 { popup.about(number(2) as crate::data::Id) } else { popup };
                    self.app.open(popup);
                }
            }
            // A dialog of this kind with one of the App's sentences about a name.
            "dialog" => {
                let kinds = [DialogKind::Alert, DialogKind::Error, DialogKind::Info, DialogKind::Success, DialogKind::Warning];
                self.app.open(Popup::dialog(kinds[number(1) as usize], crate::i18n::tf(parts[2], &[parts[3]])));
            }
            // A number that the front window keeps.
            "front-window" => {
                let id = self.app.popups().last().map_or(0, |(window, _)| window.id);
                if let Some(window) = self.app.window_mut(id) {
                    window.set(parts[1].to_owned().leak(), number(2) as i64);
                }
            }
            "no-friends" => self.app.store.friends.clear(),
            // What happened in the voice group; without a number nothing did.
            "events" => {
                use crate::data::{ChannelEvent, EventKind, Gender, Id};
                const PEOPLE: [(&str, u8, Gender); 4] =
                    [("組員馬力歐測試", 4, Gender::Male), ("監察天使測試", 5, Gender::Female), ("名字非常長的一位成員名字非常長的一位成員", 3, Gender::Male), ("Leo", 1, Gender::Male)];
                let store = &mut self.app.store;
                let (lobby, here) = (1, store.channel);
                for (index, (name, permission, gender)) in PEOPLE.into_iter().enumerate() {
                    let mut member = store.members[0].clone();
                    (member.user.id, member.user.name, member.user.gender) = (6000 + index as Id, name.into(), gender);
                    (member.permission, member.nickname, member.channel) = (permission, None, None);
                    store.members.push(member);
                }
                let event = |kind, member: Id, seconds: i64, from: Option<Id>, to: Option<Id>| {
                    let member = store.members.iter().find(|other| other.user.id == 6000 + member).unwrap().clone();
                    ChannelEvent { kind, member, from, to, at: crate::data::sample::AT - seconds }
                };
                store.channel_events = vec![
                    event(EventKind::Move, 0, 1, Some(lobby), Some(here)),
                    event(EventKind::Move, 1, 8, Some(here), Some(lobby)),
                    event(EventKind::Move, 2, 60, Some(lobby), Some(here)),
                    event(EventKind::Leave, 3, 90, Some(here), None),
                    event(EventKind::Join, 0, 130, None, Some(here)),
                ];
                store.channel_events.truncate(number(1) as usize);
                self.app.open(Popup::ChannelEvent);
            }
            // The first of five pages of old messages with a user.
            "history" => {
                let sender = Some(crate::data::Sender { name: "群主".into(), ..self.app.store.messages.iter().find_map(|message| message.sender.clone()).unwrap() });
                let at = crate::data::time::now() + 70 * 60;
                let messages = (0..12).map(|i| crate::data::Message { sender: sender.clone(), at, content: format!("Message {i}"), ..self.app.store.messages[0].clone() }).collect();
                self.app.store.history = Some(crate::data::History { messages, total: 50, page_size: 10, ..Default::default() });
                self.app.open(Popup::ChatHistory(number(1) as crate::data::Id));
            }
            // A conversation with 0 a friend, 1 a stranger or 2 a friend who is away.
            "talk" => {
                use crate::data::{Friend, Relation, Status, User, sample};
                const OTHER: crate::data::Id = 5000;
                let status = if number(1) == 2.0 { Status::Offline } else { Status::Online };
                let user = User { name: "測試好友".into(), signature: "簽名 signature 只在這裡測試".into(), vip: 0, status, ..sample::person(OTHER) };
                let store = &mut self.app.store;
                if number(1) == 1.0 {
                    store.others.push(user);
                } else {
                    let server = store.servers.iter().find(|server| server.name == "公告測試群").map(|server| server.id);
                    let known = store.friends[0].clone();
                    store.friends.push(Friend { user, relation: Relation::Friend, is_blocked: false, server, ..known });
                }
                self.app.open(Popup::DirectMessage(OTHER));
            }
            // The times and the groups of the pictures.
            "requests" => {
                let store = &mut self.app.store;
                let times = [crate::data::time::now() + 22 * 60 + 30, crate::data::time::now() - 77 * 60];
                store.invitations.truncate(number(1) as usize);
                store.friend_applications.truncate(number(1) as usize);
                for ((application, invitation), at) in store.friend_applications.iter_mut().zip(&mut store.invitations).zip(times) {
                    (application.at, invitation.at) = (at, at);
                }
                for (invitation, server) in store.invitations.iter_mut().zip(crate::data::sample::shared(2).joined.unwrap_or_default()) {
                    invitation.server = server.id;
                    store.servers.push(server);
                }
            }
            // 0 is the user, 1 a stranger with many voice groups, 2 one who shows none, and 3 one without any.
            "profile" => {
                use crate::data::{SharedServers, User, sample};
                const STRANGER: crate::data::Id = 5000;
                let badges = |count: usize| vec![sample::badge("測試徽章"); count];
                let kind = number(1) as u32;
                let user = match kind {
                    0 => User { badges: badges(13), ..sample::person(self.app.store.user.id) },
                    1 => sample::person(STRANGER),
                    2 => User { about: String::new(), badges: badges(30), ..sample::person(STRANGER) },
                    _ => User { about: String::new(), signature: String::new(), vip: 0, ..sample::person(STRANGER) },
                };
                let shared = if kind == 2 { SharedServers::default() } else { sample::shared(if kind == 1 { 12 } else { 0 }) };
                let id = user.id;
                if kind == 0 {
                    self.app.store.user = user;
                } else {
                    self.app.store.shared.insert(id, shared);
                    self.app.store.others.push(user);
                }
                self.app.open(Popup::UserInfo(id));
            }
            "crowd" => self.app.store.members = crate::data::sample::crowd(number(1) == 1.0),
            "pending" => {
                if let Some(user) = self.app.store.user_by_id(number(1) as crate::data::Id).cloned() {
                    self.app.store.friends.push(crate::data::Friend { user, note: String::new(), relation: crate::data::Relation::Pending, is_blocked: false, group: None, server: None });
                }
            }
            "applied" => drop(self.app.store.applied.insert(number(1) as crate::data::Id, String::new())),
            "announcement" => {
                let id = self.app.store.server;
                let text = format!("親愛的使用者您好：\n\n\u{3000}\u{3000}感謝各位玩家的支持和喜愛。\n第二行\n\n{}", "再次感謝您多年來的支持與陪伴，".repeat(20));
                self.app.store.servers.iter_mut().filter(|server| Some(server.id) == id).for_each(|server| server.announcement = text.clone());
            }
            // So many messages from somebody else, in the channel and in every conversation.
            "arrive" => {
                let store = &mut self.app.store;
                let message = store.messages.iter().rfind(|message| message.sender.as_ref().is_some_and(|sender| sender.id != store.user.id)).unwrap().clone();
                for index in 0..number(1) as usize {
                    let message = crate::data::Message { content: format!("Message {index}"), at: crate::data::time::now(), ..message.clone() };
                    store.messages.push(message.clone());
                    let friends: Vec<_> = store.friends.iter().map(|friend| friend.user.id).collect();
                    store.direct_messages.extend(friends.into_iter().map(|friend| (friend, message.clone())));
                }
            }
            // One of everything a text can look like.
            "looks" => {
                let sizes: String = views::emoji::TEXT_SIZES.map(|size| format!("<span style=\"font-size: {size}px\">{size}</span> ")).collect();
                let text = format!("一般 <s>刪除線</s> **粗體** *斜體* <u>底線</u> `code`\n\n{sizes}\n\n5. 從五開始\n6. 第六\n\n- 圓點\n  - 第二層\n\n<ol start=\"9\"><li>九</li><li>十</li></ol>");
                self.app.store.channels.iter_mut().for_each(|channel| channel.announcement = text.clone());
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
        self.size = self.wanted_size();
        // The system stops to draw a small window that others cover, so the window is always as large as the main one and only a part of it is saved.
        let window = ui.max_rect().size();
        let wanted = self.size.max(app::MAIN_SIZE);
        let is_ready = (window - wanted).abs().max_elem() < 1.5;
        let size = self.size;
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(pos2(0.0, 0.0), size)));
        let ui = &mut inside;
        if !is_ready {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(wanted));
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
        let part = self.part.unwrap_or(egui::Rect::from_min_size(pos2(0.0, 0.0), self.size));
        let image = image.region(&part, Some(image.width() as f32 / self.size.x.max(app::MAIN_SIZE.x)));
        let bytes: Vec<u8> = image.pixels().iter().flat_map(|pixel| pixel.to_array()).collect();
        let [width, height] = image.resolution().map(|side| side as u32);
        let path = self.folder.join(format!("{name}.png"));
        match image::save_buffer(&path, &bytes, width, height, image::ColorType::Rgba8) {
            Ok(()) => println!("{}", path.display()),
            Err(error) => eprintln!("{}: {error}", path.display()),
        }
    }
}
