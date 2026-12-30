//! The program: which windows are open, what each of them shows, and the frame loop.

use std::{collections::HashMap, sync::mpsc::Receiver};

use eframe::egui::{self, Context, Rect, Ui, Vec2, ViewportBuilder, ViewportClass, ViewportCommand, ViewportId, vec2};
use serde_json::{Value, json};

use crate::{
    accounts::Remembered,
    actions, assets,
    audio::{Player, Sound},
    autostart::Autostart,
    data::{self, Id, Store, time},
    dom::{self, Dom, El, Event, Inputs},
    fonts,
    i18n::{self, t},
    keys::Keys,
    net::{Incoming, http::Address},
    place::{self, Place},
    popups::{DialogKind, Popup},
    storage, taskbar, theme,
    tray::{Request, Tray},
    views::{
        self,
        menu::{Card, Menu},
        messages::Unread,
        settings::Settings,
    },
    video::Videos,
    voice::{Hardware, Voice},
};

pub const AUTH_SIZE: Vec2 = vec2(610.0, 450.0);
pub const MAIN_SIZE: Vec2 = place::SIZE;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Login,
    LoggingIn,
    Register,
    ChangeEnvironment,
    Home,
    Friends,
    Server,
}

impl Screen {
    pub fn is_auth(self) -> bool {
        matches!(self, Self::Login | Self::LoggingIn | Self::Register | Self::ChangeEnvironment)
    }
}

/// For so many seconds after a window appeared it is drawn again and again. On some computers with Windows the first pictures of a new
/// window are lost, and it would stay empty until the mouse moves.
const APPEARS: f64 = 1.0;
/// So many seconds after the main window the others may appear. At the same moment both stayed empty.
const ALONE: f64 = 0.5;

/// Changes in a settings window that are not saved yet.
#[derive(Default)]
pub enum Draft {
    #[default]
    None,
    Server(Box<data::Server>),
    Channel(Box<data::Channel>),
    Settings(Box<Settings>),
    Order(Vec<data::Id>),
    Crop(crate::popups::image_cropper::Crop),
}

/// How the user arranged a table: the column that orders it and the widths of the columns.
#[derive(Clone)]
pub struct TableState {
    pub sort: usize,
    pub is_ascending: bool,
    pub widths: Vec<f32>,
}

/// One window and the small things it remembers: open menu, selected tabs, switches.
#[derive(Default)]
pub struct Window {
    pub id: u64,
    pub dom: Dom,
    pub unread: Unread,
    pub menu: Option<Menu>,
    pub card: Option<Card>,
    /// The voice group that a popup is about, or the one from where it was opened.
    server: data::Id,
    /// A picture from a message that covers the window.
    pub picture: Option<String>,
    /// People or lines that are marked in a list of this window.
    pub chosen: Vec<data::Id>,
    /// Groups in a list of this window that the user closed; all are open when the window opens.
    pub closed: Vec<data::Id>,
    pub draft: Draft,
    pub tables: HashMap<&'static str, TableState>,
    values: HashMap<&'static str, i64>,
    was_shown: bool,
    /// When it was drawn for the first time.
    since: Option<f64>,
    pub is_maximized: bool,
    /// It does not take the keyboard when it opens.
    is_quiet: bool,
    /// Its place in the task bar shines until the user looks at it.
    wants_attention: bool,
    /// When it stops to shake after a nudge.
    shakes_until: f64,
    /// Keys for the next frame.
    keys: Vec<egui::Event>,
}

/// In one frame egui handles all keys before the mouse, whatever came first. "Select all" right after a click into a field would then be lost, and
/// what is pasted next would stand beside the old text. Keeps the keys that came after a click for the next frame, and gives back those of the last one.
fn keep_keys(kept: &mut Vec<egui::Event>, events: &mut Vec<egui::Event>) {
    use egui::Event;
    let old = std::mem::take(kept);
    if let Some(click) = events.iter().position(|event| matches!(event, Event::PointerButton { pressed: true, .. })) {
        let is_key = |event: &mut Event| matches!(event, Event::Key { .. } | Event::Text(_) | Event::Paste(_) | Event::Copy | Event::Cut | Event::Ime(_));
        kept.extend(events.extract_if(click.., is_key));
    }
    events.splice(0..0, old);
}

impl Window {
    /// A number or switch of this window, 0 until it is set.
    pub fn get(&self, name: &str) -> i64 {
        self.values.get(name).copied().unwrap_or(0)
    }

    pub fn is(&self, name: &str) -> bool {
        self.get(name) != 0
    }

    pub fn set(&mut self, name: &'static str, value: i64) {
        self.values.insert(name, value);
    }

    pub fn toggle_group(&mut self, group: data::Id) {
        match self.closed.iter().position(|other| *other == group) {
            Some(place) => drop(self.closed.remove(place)),
            None => self.closed.push(group),
        }
    }

    pub fn toggle(&mut self, name: &'static str) {
        self.set(name, i64::from(!self.is(name)));
    }

    /// Key of a text field of this window in [`Inputs`].
    pub fn key(&self, name: &str) -> String {
        format!("{}/{name}", self.id)
    }
}

pub struct App {
    pub store: Store,
    pub settings: Settings,
    pub inputs: Inputs,
    pub screen: Screen,
    /// The main window first, then the popups from back to front.
    windows: Vec<(Window, Option<Popup>)>,
    /// Index of the window whose handlers are running.
    current: usize,
    next_id: u64,
    /// Channels, categories and friend groups that are folded.
    pub collapsed: std::collections::HashSet<String>,
    pub selected: String,
    /// What the user is dragging in the channel tree: these members.
    pub dragged: Option<views::Dragged>,
    /// The names of the same people for the service, also while nobody is signed in.
    pub muted_names: Vec<String>,
    /// People whose voice the user does not want to hear.
    pub muted: std::collections::HashSet<data::Id>,
    /// Seconds since the program started, as of this frame.
    pub now: f64,
    /// When the pretended login ends.
    pub login_done_at: f64,
    /// The voice group that is being entered, and when that ends.
    pub joining: Option<(data::Id, f64)>,
    /// The window with a notice of the system: which one, and since when it rises or, when closed, sinks.
    pub notice: Option<(i64, f64)>,
    pub is_maximized: bool,
    pub main_size: Vec2,
    /// Where the main window was after the login, once that is known.
    place: Option<Place>,
    /// The screens of this computer, as long as the login is shown.
    screens: Vec<Rect>,
    /// Themes the user made, the newest first.
    pub themes: Vec<theme::Theme>,
    /// The "about" popup does not open at the start.
    pub is_disclaimer_hidden: bool,
    /// What is in the settings file.
    saved: Option<Value>,
    pub player: Player,
    pub voice: Voice,
    /// How many breaks of the connection that sends the user's voice were told.
    pub told_breaks: u32,
    pub is_registering: bool,
    shown_title: String,
    /// When the recording of the channel began.
    pub recording_since: Option<f64>,
    /// The channel in which the sound of the computer is sent, too.
    pub mixing_in: Option<Id>,
    pub videos: Videos,
    /// The devices of this computer are shown, not made-up ones.
    pub has_devices: bool,
    tray: Option<Tray>,
    /// The main window is only in the tray.
    is_hidden: bool,
    pub is_speaking_key_pressed: bool,
    /// When the mouse moved the last time.
    pub last_active: f64,
    /// The status is "idle" because the mouse rested.
    pub is_idle: bool,
    /// The user chose another status than "online".
    pub is_status_chosen: bool,
    /// Both and the status, as of the last look.
    pub known_status: Option<(bool, bool, data::Status)>,
    /// Text colours the user chose, the newest first.
    pub recent_colors: Vec<egui::Color32>,
    /// When to look for changes that belong into it.
    save_at: f64,
    /// The service to sign in to; without one everything is made up.
    pub address: Option<Address>,
    /// What the threads of the session have to say.
    pub inbox: Option<Receiver<Incoming>>,
    /// The accounts on the login page.
    pub remembered: Remembered,
    /// Those of the settings file, until a service is used.
    pub from_file: Remembered,
    pub keys: Keys,
    /// Only the real program may change how the computer starts, not pictures and tests.
    pub autostart: Option<Autostart>,
    /// The password that was filled in for a remembered account.
    pub filled_password: String,
    /// A picture that an editor showed as missing has come.
    pub has_new_pictures: bool,
    /// When the connection was lost.
    pub offline_since: Option<f64>,
    /// What has to arrive after a lost connection before the lists are read again.
    pub awaited: Vec<&'static str>,
    /// Voice groups that the service was asked to let the user into, and when it is too late for an answer. The oldest is the first.
    pub unanswered: Vec<(data::Id, f64)>,
    /// The channel whose mode the user is changing, and its mode until then.
    pub switching: Option<(data::Id, data::VoiceMode)>,
    /// The voice group that is shown and its announcement.
    pub entered: Option<(data::Id, String)>,
    /// When to read the announcements and recommendations for everybody again.
    pub news_at: f64,
    /// When voice groups may be looked for again, and what the last search was for.
    pub searched: String,
    pub search_at: Option<f64>,
}

/// Changes are written this many seconds after the last one.
const SAVE_DELAY: f64 = 0.5;

impl App {
    pub fn new(ctx: &Context) -> Self {
        ctx.set_theme(egui::Theme::Light);
        ctx.all_styles_mut(|style| {
            // Chrome draws text on macOS stronger than its outlines. With this, a line of text has as much ink as there.
            if cfg!(target_os = "macos") {
                style.visuals.text_options.color_transfer_function = egui::epaint::FontColorTransferFunction::Gamma(0.55);
            }
            style.visuals.selection.bg_fill = dom::SELECTION.0;
            style.visuals.selection.stroke.color = dom::SELECTION.1.unwrap_or(egui::Color32::BLACK);
            style.visuals.text_cursor.stroke = egui::Stroke::new(1.0, egui::Color32::BLACK);
        });
        ctx.options_mut(|options| {
            options.zoom_with_keyboard = false;
        });
        let mut app = Self {
            store: data::fake_store(),
            settings: Default::default(),
            inputs: Inputs::default(),
            screen: Screen::Login,
            windows: vec![(Window::default(), None)],
            current: 0,
            next_id: 1,
            collapsed: Default::default(),
            selected: String::new(),
            dragged: None,
            muted_names: Vec::new(),
            muted: Default::default(),
            now: 0.0,
            login_done_at: 0.0,
            joining: None,
            notice: None,
            is_maximized: false,
            themes: Vec::new(),
            is_disclaimer_hidden: false,
            saved: None,
            player: Player::default(),
            voice: Voice::default(),
            told_breaks: 0,
            is_registering: false,
            shown_title: String::new(),
            recording_since: None,
            mixing_in: None,
            videos: Videos::default(),
            has_devices: false,
            tray: None,
            is_hidden: false,
            is_speaking_key_pressed: false,
            last_active: 0.0,
            is_idle: false,
            is_status_chosen: false,
            known_status: None,
            recent_colors: Vec::new(),
            save_at: 0.0,
            address: None,
            inbox: None,
            remembered: Remembered::made_up(),
            from_file: Remembered::default(),
            keys: Keys::NONE,
            autostart: None,
            filled_password: String::new(),
            has_new_pictures: false,
            offline_since: None,
            awaited: Vec::new(),
            unanswered: Vec::new(),
            switching: None,
            entered: None,
            news_at: 0.0,
            search_at: None,
            searched: String::new(),
            main_size: MAIN_SIZE,
            place: None,
            screens: Vec::new(),
        };
        app.fill_login();
        app.inputs.set_rich("message", &[], Some(views::MESSAGE_LOOK));
        app.inputs.set("signature", app.store.user.signature.clone());
        app
    }

    /// The window whose handler is running.
    pub fn window(&self) -> &Window {
        &self.windows[self.current.min(self.windows.len() - 1)].0
    }

    pub fn win(&mut self) -> &mut Window {
        let index = self.current.min(self.windows.len() - 1);
        &mut self.windows[index].0
    }

    /// The voice group that the window is about whose handler is running; for the main window, the one the user is in.
    pub fn here(&self) -> data::Id {
        if self.current == 0 { self.store.server.unwrap_or(0) } else { self.window().server }
    }

    /// What the window whose handler is running shows; nothing for the main window.
    pub fn popup(&self) -> Option<&Popup> {
        self.windows[self.current.min(self.windows.len() - 1)].1.as_ref()
    }

    pub fn window_mut(&mut self, id: u64) -> Option<&mut Window> {
        self.windows.iter_mut().map(|(window, _)| window).find(|window| window.id == id)
    }

    pub fn main_window(&self) -> &Window {
        &self.windows[0].0
    }

    pub fn main_window_mut(&mut self) -> &mut Window {
        &mut self.windows[0].0
    }

    /// Opens a popup in place of an open one of the same kind. It does not take the keyboard, so that somebody who speaks by holding a key goes on.
    pub fn open(&mut self, popup: Popup) {
        let server = if let Popup::ServerSetting(id) | Popup::MemberApplicationSetting(id) = popup { id } else { self.here() };
        let mut window = Window { id: self.next_id, server, ..Default::default() };
        self.next_id += 1;
        // Whoever enters a channel wants to type its password at once.
        window.is_quiet = !matches!(popup, Popup::ChannelPassword(_));
        window.wants_attention = true;
        let old = self.windows.iter().position(|(_, open)| open.as_ref().is_some_and(|open| open.is_same(&popup)));
        if let Some(old) = old {
            self.drop_window(old);
        }
        popup.prepare(self, &mut window);
        self.load_for(&popup, window.id);
        self.windows.push((window, Some(popup)));
    }

    /// Opens a popup with pages at one of them, also when it is open already.
    pub fn open_at(&mut self, popup: Popup, page: i64) {
        self.open(popup.clone());
        if let Some((window, _)) = self.windows.iter_mut().find(|(_, open)| open.as_ref().is_some_and(|open| open.is_same(&popup))) {
            window.set("tab", page);
        }
    }

    /// Lets the front popup be the one whose handlers run.
    #[cfg(test)]
    pub fn current_for_test(&mut self) {
        self.current = self.windows.len() - 1;
    }

    /// Shakes the window of a conversation for a moment.
    pub fn shake(&mut self, with: data::Id) {
        let until = self.now + 0.5;
        if let Some((window, _)) = self.windows.iter_mut().find(|(_, popup)| *popup == Some(Popup::DirectMessage(with))) {
            window.shakes_until = until;
        }
    }

    /// Opens a popup that the user did not ask for: it does not take the keyboard, and one that is open stays where it is.
    pub fn open_behind(&mut self, popup: Popup) {
        match self.windows.iter_mut().find(|(_, open)| open.as_ref().is_some_and(|open| open.is_same(&popup))) {
            Some((window, _)) => window.wants_attention = true,
            None => self.open(popup),
        }
    }

    /// Closes the popup whose handler is running.
    pub fn close(&mut self) {
        if self.current > 0 {
            let id = self.windows[self.current].0.id;
            self.close_window(id);
        }
    }

    pub fn close_window(&mut self, id: u64) {
        if let Some(index) = self.windows.iter().position(|(window, _)| window.id == id && id != 0) {
            self.drop_window(index);
        }
    }

    fn drop_window(&mut self, index: usize) {
        if let (_, Some(Popup::DirectMessage(with))) = self.windows.remove(index) {
            // What was said is in the history of the conversation.
            self.store.direct_messages.retain(|(other, _)| *other != with);
        }
        if self.current == index {
            // The rest of this frame's handlers go to the main window.
            self.current = 0;
        } else if self.current > index {
            self.current -= 1;
        }
    }

    pub fn close_popups(&mut self) {
        self.windows.truncate(1);
        self.current = 0;
    }

    pub fn popups(&self) -> impl Iterator<Item = (&Window, &Popup)> {
        self.windows.iter().filter_map(|(window, popup)| popup.as_ref().map(|popup| (window, popup)))
    }

    /// Moves between the login screens and the main window, which have different window sizes.
    pub fn go(&mut self, ctx: &Context, screen: Screen) {
        if self.screen.is_auth() != screen.is_auth() {
            let root = ViewportId::ROOT;
            let old = ctx.input_for(root, |i| i.viewport().outer_rect);
            let is_main = !screen.is_auth();
            let bounds = match self.place {
                Some(place) if is_main => Some(place::visible(place.bounds, &self.screens)),
                _ if is_main => old.map(|old| place::middle(old, &self.screens)),
                _ => old.map(|old| Rect::from_center_size(old.center(), AUTH_SIZE)),
            };
            let size = bounds.map_or(if is_main { MAIN_SIZE } else { AUTH_SIZE }, |bounds| bounds.size());
            if !is_main {
                ctx.send_viewport_cmd_to(root, ViewportCommand::Maximized(false));
            }
            let min = if is_main { place::MIN_SIZE } else { AUTH_SIZE };
            for command in [ViewportCommand::Resizable(is_main), ViewportCommand::MinInnerSize(min), ViewportCommand::InnerSize(size)] {
                ctx.send_viewport_cmd_to(root, command);
            }
            if let Some(bounds) = bounds {
                ctx.send_viewport_cmd_to(root, ViewportCommand::OuterPosition(bounds.min));
            }
            if is_main && self.place.is_some_and(|place| place.is_maximized) {
                ctx.send_viewport_cmd_to(root, ViewportCommand::Maximized(true));
            }
            self.close_popups();
        }
        self.screen = screen;
    }

    /// Marks a line of a tree, or takes the mark away when it has it.
    pub fn select(&mut self, key: &str) {
        self.selected = if self.selected == key { String::new() } else { key.to_owned() };
    }

    pub fn toggle_collapsed(&mut self, key: &str) {
        if !self.collapsed.remove(key) {
            self.collapsed.insert(key.to_owned());
        }
    }

    /// Takes over what the user confirmed in the system settings.
    pub fn apply_settings(&mut self, ctx: &Context, settings: Settings) {
        self.settings = settings;
        fonts::choose(ctx, self.settings.text("font"), i18n::locale());
        dom::set_base_size(self.settings.get("fontSize") as f32);
        let level = if self.settings.is("isAlwaysOnTop") { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::WindowLevel(level));
    }

    pub fn set_locale(&mut self, ctx: &Context, code: &str) {
        i18n::set_locale(code);
        // Some languages have a font of their own.
        fonts::choose(ctx, self.settings.text("font"), i18n::locale());
        ctx.request_repaint();
    }

    /// Goes back to how the program was when it was closed.
    pub fn restore(&mut self, ctx: &Context) {
        let saved = storage::load();
        i18n::set_locale(saved["locale"].as_str().unwrap_or(i18n::system_locale()));
        let mut settings = Settings::default();
        settings.read_json(&saved["settings"]);
        self.apply_settings(ctx, settings);
        self.themes = saved["themes"].as_array().into_iter().flatten().filter_map(storage::theme_from_json).collect();
        if let Some(theme) = storage::theme_from_json(&saved["theme"]) {
            theme::set(theme);
        }
        self.is_disclaimer_hidden = saved["isDisclaimerHidden"] == true;
        self.recent_colors = saved["recentTextColors"].as_array().into_iter().flatten().filter_map(|color| theme::hex(color.as_str()?)).collect();
        self.muted_names = saved["mutedUsers"].as_array().into_iter().flatten().filter_map(|name| name.as_str().map(str::to_owned)).collect();
        self.place = Place::from_json(&saved["mainWindowState"]);
        self.from_file = Remembered::from_json(&saved);
        self.saved = Some(self.to_json());
        if !self.is_disclaimer_hidden {
            self.open(Popup::AboutUs);
        }
    }

    /// Sounds and the tray icon, which pictures and tests do without. Needs the main thread.
    pub fn connect_system(&mut self, ctx: &Context) {
        self.player = Player::start();
        self.voice = Voice::start(ctx, Hardware::Computer);
        self.has_devices = true;
        self.autostart = Autostart::of_system();
        self.tray = Tray::new(ctx);
        taskbar::keep_in_reach();
    }

    pub fn has_tray(&self) -> bool {
        self.tray.is_some()
    }

    pub fn set_hidden(&mut self, ctx: &Context, is_hidden: bool) {
        self.is_hidden = is_hidden;
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(!is_hidden));
        if !is_hidden {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
        }
    }

    /// Does what was chosen in the menu of the tray icon.
    /// What the task bar and the tray icon say.
    fn title(&self) -> String {
        let mark = crate::storage::profile_mark();
        if self.screen.is_auth() || self.store.user.name.is_empty() {
            format!("RiceCall v{}{mark}", env!("CARGO_PKG_VERSION"))
        } else {
            format!("{} · RiceCall{mark}", self.store.user.name)
        }
    }

    /// The popup whose handlers run.
    pub fn shown(&self) -> Option<&Popup> {
        self.windows[self.current].1.as_ref()
    }

    fn answer_tray(&mut self, ctx: &Context) {
        let (is_logged_in, title) = (!self.screen.is_auth(), self.title());
        if self.shown_title != title {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Title(title.clone()));
            self.shown_title.clone_from(&title);
        }
        let Some(tray) = &mut self.tray else { return };
        tray.update(is_logged_in, &title);
        for request in tray.requests() {
            match request {
                Request::Open => self.set_hidden(ctx, false),
                Request::Logout => {
                    self.log_out(ctx, None);
                    self.set_hidden(ctx, false);
                }
                Request::Exit => ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close),
            }
        }
    }

    /// Looks for changed settings in a moment, when the user may be done with them.
    pub fn save_soon(&mut self) {
        self.save_at = self.now + SAVE_DELAY;
    }

    fn to_json(&self) -> Value {
        let mut saved = if self.address.is_some() { &self.remembered } else { &self.from_file }.to_json();
        let others = json!({
            "locale": i18n::locale(),
            "settings": self.settings.to_json(),
            "theme": storage::theme_to_json(&theme::current()),
            "themes": self.themes.iter().map(storage::theme_to_json).collect::<Vec<_>>(),
            "isDisclaimerHidden": self.is_disclaimer_hidden,
            "mainWindowState": self.place.map(Place::to_json),
            "mutedUsers": self.muted_names,
            "recentTextColors": self.recent_colors.iter().map(|color| storage::color_text(*color)).collect::<Vec<_>>(),
        });
        saved.as_object_mut().unwrap().extend(others.as_object().unwrap().clone());
        saved
    }

    /// Writes the file when something in it changed. Without [`Self::restore`] nothing is ever written.
    pub fn save(&mut self) {
        self.note_session();
        let now = self.to_json();
        if self.saved.as_ref().is_some_and(|saved| *saved != now) {
            if let Err(error) = storage::save(&now) {
                eprintln!("the settings were not saved: {error}");
            }
            self.saved = Some(now);
        }
    }

    /// Shows where the user is in the list of channels.
    pub fn show_me(&mut self) {
        let channel = self.store.channel;
        let category = self.store.channel_by_id(channel).and_then(|channel| channel.category);
        for id in [Some(channel), category].into_iter().flatten() {
            self.collapsed.remove(&format!("channel-{id}"));
        }
        self.main_window_mut().dom.reveal("me");
    }

    pub fn locate_me(&mut self) {
        self.show_me();
        self.selected = format!("user-{}", self.store.user.id);
    }

    pub fn open_channels(&mut self) {
        self.collapsed.retain(|key| !key.starts_with("channel-"));
    }

    /// Hears somebody no more, or again.
    pub fn toggle_user(&mut self, id: data::Id) {
        if !self.muted.remove(&id) {
            self.muted.insert(id);
        }
        if self.store.is_live() {
            self.muted_names = self.muted.iter().map(|id| self.store.name_of(*id)).collect();
            self.muted_names.sort_unstable();
        }
    }

    pub fn message_to(&mut self, id: data::Id) {
        if id != self.store.user.id {
            self.open(Popup::DirectMessage(id));
        }
    }

    /// Starts entering a voice group; nothing happens when the user is in it already.
    pub fn join_server(&mut self, id: data::Id) {
        if self.joining.is_some() || self.store.server == Some(id) {
            return;
        }
        if self.store.is_live() {
            self.ask_to_enter(id);
        } else {
            self.joining = Some((id, self.now + 0.8));
        }
    }

    pub fn enter_server(&mut self, id: data::Id) {
        self.store.join_server(id);
        self.inputs.set("message", "");
        self.entered_server();
    }

    /// Shows the voice group when the user has just come into it, and its announcement when that is new.
    pub fn entered_server(&mut self) {
        let server = self.store.current_server();
        let now = (server.id, server.announcement);
        if self.entered.as_ref().is_none_or(|(id, _)| *id != now.0) {
            self.screen = Screen::Server;
        }
        if self.entered.as_ref() != Some(&now) && !now.1.is_empty() {
            self.open(Popup::ServerAnnouncement);
        }
        self.entered = Some(now);
    }

    fn view(&self, index: usize) -> Vec<El> {
        let (window, popup) = &self.windows[index];
        let mut roots = vec![match popup {
            Some(popup) => popup.view(self, window),
            None => views::root(self, window),
        }];
        roots.extend(self.dragged.as_ref().filter(|_| index == 0).and_then(|dragged| dragged.view(self)));
        roots.extend(window.picture.as_ref().map(|address| views::picture_viewer(address, self.main_size)));
        roots.extend(window.menu.as_ref().map(|menu| menu.view(self)));
        roots.extend(window.card.as_ref().and_then(|card| card.view(self)));
        roots
    }

    /// Puts a picture into an editor; with a service it goes there first.
    pub fn send_picture(&mut self, key: &str, name: String, file: Vec<u8>) {
        const MOST: usize = 5 * 1024 * 1024;
        if file.len() > MOST {
            return self.open(Popup::dialog(DialogKind::Alert, t("image-too-large")));
        }
        let key = key.to_owned();
        let Some(live) = &self.store.live else {
            if let Some(pixels) = assets::decode(&file) {
                self.inputs.insert_picture(&key, &assets::add(pixels), &name);
            }
            return;
        };
        let folder = if key.contains("announcement") { "announcement" } else { "message" };
        live.link.run(
            move |service| service.upload(folder, &time::now_ms().to_string(), &file).map(|data| (data, file)),
            move |app, answer| match answer {
                Ok((data, file)) => {
                    let address = data["imageUrl"].as_str().unwrap_or_default().to_owned();
                    assets::put(address.clone(), Some(file));
                    app.inputs.insert_picture(&key, &address, &name);
                }
                Err(failure) => app.show_failure(&failure),
            },
        );
    }

    /// Lays out and draws window `index` and runs the handlers of what happened in it.
    pub fn show(&mut self, ui: &mut Ui, index: usize) {
        if std::mem::take(&mut self.has_new_pictures) {
            // Editors keep the drawn characters, a picture that was missing among them.
            fonts::install(ui.ctx());
        }
        let since = *self.windows[index].0.since.get_or_insert(self.now);
        if self.now - since < APPEARS {
            ui.ctx().request_repaint();
        }
        self.current = index;
        let keys = &mut self.windows[index].0.keys;
        ui.ctx().input_mut(|i| keep_keys(keys, &mut i.events));
        if !keys.is_empty() {
            ui.ctx().request_repaint();
        }
        // A field that waits for a key gets it before anything else.
        crate::popups::listen(self, ui.ctx());
        let roots = self.view(index);
        let id = self.windows[index].0.id;
        let mut dom = std::mem::take(&mut self.windows[index].0.dom);
        let is_maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        let mut canvas = place::canvas(ui.max_rect(), cfg!(windows), is_maximized, ui.pixels_per_point());
        if self.now < self.windows[index].0.shakes_until {
            // A new place in each frame, up to five points away.
            let step = (self.now * 60.0) as i32;
            canvas = canvas.translate(vec2((step * 7 % 11 - 5) as f32, (step * 5 % 11 - 5) as f32));
            ui.ctx().request_repaint();
        }
        let acts = dom.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(canvas)), roots, &mut self.inputs);
        self.windows[index].0.dom = dom;
        if let Some((key, picture)) = self.inputs.pasted.take() {
            let [width, height] = picture.resolution().map(|side| side as u32);
            if let Some(pixels) = image::RgbaImage::from_raw(width, height, picture.pixels().iter().flat_map(|pixel| pixel.to_srgba_unmultiplied()).collect()) {
                self.send_picture(&key, "image.png".to_owned(), assets::png(&pixels));
            }
        }
        if let Some((field, event)) = self.inputs.menu.take() {
            self.windows[index].0.menu = Some(Menu::text_field(&event, field));
        }
        if let Some(card) = &mut self.windows[index].0.card {
            card.is_hovered = false;
        }
        views::messages::follow(self, ui.ctx());
        if index == 0 {
            actions::hot_keys(self, ui.ctx());
        }
        let place = (self.store.server, self.store.channel);
        for (act, event) in acts {
            act(self, &event);
            if !event.is_hover {
                self.save_soon();
                event.ctx.request_repaint();
            }
        }
        if (self.store.server, self.store.channel) != place {
            self.is_speaking_key_pressed = false;
            self.play(if self.store.server.is_some() { Sound::EnterChannel } else { Sound::LeaveChannel });
        }
        if let Some((window, _)) = self.windows.iter_mut().find(|(window, _)| window.id == id)
            && window.card.as_ref().is_some_and(|card| !card.is_hovered)
        {
            window.card = None;
            ui.ctx().request_repaint();
        }
        if let Some((Window { menu: Some(menu), .. }, _)) = self.windows.iter_mut().find(|(window, _)| window.id == id) {
            menu.settle(ui.ctx(), self.now);
        }
        self.current = 0;
    }

    /// Notices where the user puts the main window.
    fn follow_window(&mut self, ctx: &Context, frame: &eframe::Frame) {
        if self.screen.is_auth() {
            let monitors = frame.winit_window().map(|window| window.available_monitors().collect::<Vec<_>>()).unwrap_or_default();
            self.screens = monitors
                .into_iter()
                .map(|monitor| {
                    let (min, size) = (monitor.position(), monitor.size());
                    let scale = monitor.scale_factor() as f32;
                    Rect::from_min_size(egui::pos2(min.x as f32, min.y as f32) / scale, vec2(size.width as f32, size.height as f32) / scale)
                })
                .collect();
            return;
        }
        let (outer, is_minimized) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().minimized.unwrap_or(false)));
        // Just after the login the window still has the size of the login page.
        let Some(outer) = outer.filter(|outer| outer.width() >= place::MIN_SIZE.x) else { return };
        let old = self.place.unwrap_or(Place { bounds: outer, is_maximized: false });
        let place = old.follow(Some(outer), self.is_maximized, is_minimized || self.is_hidden);
        if self.place != Some(place) {
            self.place = Some(place);
            self.save_soon();
        }
    }

    /// Puts the video where its card is in the main window now.
    pub fn show_video(&mut self, ctx: &Context, frame: &eframe::Frame) {
        self.videos.follow(&self.windows[0].0.dom.places, frame, ctx);
    }

    fn show_popups(&mut self, ctx: &Context) {
        let ids: Vec<u64> = self.windows.iter().skip(1).map(|(window, _)| window.id).collect();
        for id in ids {
            let Some(index) = self.windows.iter().position(|(window, _)| window.id == id) else { continue };
            let Some(popup) = &self.windows[index].1 else { continue };
            let size = popup.size();
            let viewport = ViewportId::from_hash_of(("popup", id));
            let mut builder = window_builder(size, popup.is_resizable()).with_title("RiceCall");
            let window = &mut self.windows[index].0;
            let is_new = !window.was_shown;
            if is_new {
                window.was_shown = true;
                builder = builder.with_active(!window.is_quiet);
                if let Some(main) = ctx.input(|i| i.viewport().outer_rect) {
                    let offset = 18.0 * (index as f32 - 1.0);
                    builder = builder.with_position((main.center() - size / 2.0 + vec2(offset, offset)).max(egui::Pos2::ZERO));
                }
            }
            if ctx.input_for(viewport, |i| i.focused) {
                window.wants_attention = false;
            } else if !is_new && std::mem::take(&mut window.wants_attention) {
                ctx.send_viewport_cmd_to(viewport, ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
            }
            let is_closed = ctx.show_viewport_immediate(viewport, builder, |ui, class| {
                if class == ViewportClass::EmbeddedWindow {
                    return false;
                }
                if let Some(index) = self.windows.iter().position(|(window, _)| window.id == id) {
                    self.windows[index].0.is_maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                    self.show(ui, index);
                }
                ui.ctx().input(|i| i.viewport().close_requested())
            });
            if is_new {
                taskbar::keep_in_reach();
            }
            if is_closed {
                self.close_window(id);
            }
        }
    }
}

/// The picture of the program in the Dock or the task bar.
pub fn icon() -> egui::IconData {
    let pixels = assets::decode(include_bytes!("../assets/app_icon.png")).expect("a picture");
    egui::IconData { width: pixels.width(), height: pixels.height(), rgba: pixels.into_raw() }
}

/// Every window draws its own title bar.
pub fn window_builder(size: Vec2, is_resizable: bool) -> ViewportBuilder {
    ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size(size.min(place::MIN_SIZE))
        .with_resizable(is_resizable)
        .with_decorations(false)
        .with_has_shadow(true)
}

/// The edge of a resizable window without a system frame; dragging it changes the size.
fn resize_edges(ui: &Ui, rect: Rect) {
    let ctx = ui.ctx();
    let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) else { return };
    let edge = 4.0;
    let (left, right) = (pos.x - rect.left() < edge, rect.right() - pos.x < edge);
    let (top, bottom) = (pos.y - rect.top() < edge, rect.bottom() - pos.y < edge);
    use egui::{CursorIcon, ResizeDirection::*};
    let (direction, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (NorthWest, CursorIcon::ResizeNorthWest),
        (_, true, true, _) => (NorthEast, CursorIcon::ResizeNorthEast),
        (true, _, _, true) => (SouthWest, CursorIcon::ResizeSouthWest),
        (_, true, _, true) => (SouthEast, CursorIcon::ResizeSouthEast),
        (true, ..) => (West, CursorIcon::ResizeWest),
        (_, true, ..) => (East, CursorIcon::ResizeEast),
        (_, _, true, _) => (North, CursorIcon::ResizeNorth),
        (_, _, _, true) => (South, CursorIcon::ResizeSouth),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

impl eframe::App for App {
    /// Runs also while the main window is hidden.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.now = ctx.input(|i| i.time);
        self.answer_tray(ctx);
        self.receive();
        self.tell_voice();
        if self.is_hidden {
            self.watch_idle(ctx);
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        (self.now, self.is_maximized) = ctx.input(|i| (i.time, i.viewport().maximized.unwrap_or(false)));
        self.main_size = ui.max_rect().size();
        self.follow_window(&ctx, frame);
        self.show(ui, 0);
        if !ctx.input(|i| i.pointer.primary_down()) {
            // Released beside every channel.
            self.dragged = None;
        }
        self.show_video(&ctx, frame);
        if !self.screen.is_auth() && !self.is_maximized {
            resize_edges(ui, ui.max_rect());
        }
        if self.windows[0].0.since.is_some_and(|since| self.now - since >= ALONE) {
            self.show_popups(&ctx);
        }
        views::tick(self, &ctx);
        self.watch_idle(&ctx);
        self.tell_voice();
        if self.save_at > 0.0 {
            if self.now >= self.save_at {
                self.save_at = 0.0;
                self.save();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(self.save_at - self.now));
            }
        }
    }

    fn raw_input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        self.videos.add_events(input, ctx);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.save();
        self.say_goodbye();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [1.0, 1.0, 1.0, 1.0]
    }
}

/// Handler that closes the popup it belongs to.
pub fn close(app: &mut App, _: &Event) {
    app.close();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws the main window at this moment and says whether egui wants to draw it again at once.
    fn draw(app: &mut App, ctx: &Context, now: f64) -> bool {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, MAIN_SIZE)), time: Some(now), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest()));
        output.textures_delta.clear();
        output.viewport_output[&ViewportId::ROOT].repaint_delay.is_zero()
    }

    /// Runs one frame of a window in which all of this happens.
    fn frame(app: &mut App, ctx: &Context, index: usize, events: Vec<egui::Event>) {
        app.now += 0.1;
        let size = app.windows[index].1.as_ref().map_or(MAIN_SIZE, Popup::size);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(app.now), events, ..Default::default() };
        ctx.run_ui(input, |ui| app.show(ui, index)).textures_delta.clear();
    }

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    fn click(pos: egui::Pos2, button: egui::PointerButton) -> [egui::Event; 3] {
        let press = |pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE };
        [egui::Event::PointerMoved(pos), press(true), press(false)]
    }

    /// The system settings with the size of the texts selected, and the place of the button that saves.
    fn settings_with_size_selected(ctx: &Context) -> (App, String, egui::Pos2) {
        let mut app = App::new(ctx);
        app.settings.set("fontSize", 14);
        app.open(Popup::SystemSetting);
        frame(&mut app, ctx, 1, vec![]);
        let field = app.windows[1].0.key("fontSize");
        app.inputs.focus(&field);
        frame(&mut app, ctx, 1, vec![]);
        frame(&mut app, ctx, 1, vec![key(egui::Key::A, egui::Modifiers::COMMAND)]);
        let size = app.windows[1].1.as_ref().unwrap().size();
        (app, field, egui::Pos2::ZERO + size - vec2(125.0, 18.0))
    }

    #[test]
    fn the_task_bar_names_the_user() {
        let mut app = App::new(&Context::default());
        app.screen = Screen::Login;
        assert_eq!(app.title(), format!("RiceCall v{}", env!("CARGO_PKG_VERSION")));
        app.screen = Screen::Home;
        app.store.user.name = "Amy".into();
        assert_eq!(app.title(), "Amy · RiceCall");
    }

    #[test]
    fn escape_closes_only_the_notice_of_a_closed_voice_group() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.open(Popup::MembersOnlyServer(1));
        app.open(Popup::SearchUser);
        for index in [2, 1] {
            frame(&mut app, &ctx, index, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        }
        assert!(app.popups().map(|(_, popup)| popup).eq([&Popup::SearchUser]));
    }

    #[test]
    fn there_is_one_window_of_each_kind() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        let shown = |app: &App| app.popups().map(|(window, popup)| (window.id, popup.title(app))).collect::<Vec<_>>();
        app.open(Popup::EditNickname(2));
        app.open(Popup::UserInfo(2));
        app.open(Popup::UserInfo(3));
        let before = shown(&app);
        assert_eq!(before.len(), 3);
        app.open(Popup::EditNickname(3));
        let after = shown(&app);
        assert_eq!(after.len(), 3);
        assert!(after[..2] == before[1..] && after[2].0 > before[2].0, "a new window, in front");
        // A question and an error stand beside each other.
        app.open(Popup::confirm("a", |_| {}));
        app.open(Popup::dialog(DialogKind::Error, "b"));
        app.open(Popup::confirm("c", |_| {}));
        assert_eq!(app.popups().filter_map(|(_, popup)| popup.dialog_text()).collect::<Vec<_>>(), ["b", "c"]);
    }

    #[test]
    fn a_conversation_is_empty_when_its_window_opens_again() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.store.direct_messages.clear();
        app.open(Popup::DirectMessage(2));
        for with in [2, 3] {
            app.store.send_direct_message(with, "hi");
        }
        let id = app.popups().next().unwrap().0.id;
        app.close_window(id);
        assert_eq!(app.store.direct_messages.iter().map(|(with, _)| *with).collect::<Vec<_>>(), [3]);
    }

    #[test]
    fn a_number_is_not_corrected_while_it_is_typed() {
        let ctx = Context::default();
        let (mut app, field, save) = settings_with_size_selected(&ctx);
        for digit in ["1", "2"] {
            frame(&mut app, &ctx, 1, vec![egui::Event::Text(digit.to_owned())]);
        }
        assert_eq!(app.inputs.get(&field), "12");
        frame(&mut app, &ctx, 1, click(save, egui::PointerButton::Primary).to_vec());
        assert_eq!((app.windows.len(), app.settings.get("fontSize")), (1, 12));
    }

    #[test]
    fn the_arrow_keys_change_a_number() {
        let ctx = Context::default();
        let (mut app, field, save) = settings_with_size_selected(&ctx);
        let press = |arrow| vec![key(arrow, egui::Modifiers::NONE)];
        assert_eq!(app.inputs.get(&field), "14");
        for expected in ["13", "12"] {
            frame(&mut app, &ctx, 1, press(egui::Key::ArrowDown));
            assert_eq!(app.inputs.get(&field), expected);
        }
        for _ in 0..5 {
            frame(&mut app, &ctx, 1, press(egui::Key::ArrowUp));
        }
        assert_eq!(app.inputs.get(&field), "14", "no more than the App allows");
        frame(&mut app, &ctx, 1, click(save, egui::PointerButton::Primary).to_vec());
        assert_eq!(app.settings.get("fontSize"), 14);
    }

    #[test]
    fn a_number_is_corrected_when_its_field_is_left() {
        let ctx = Context::default();
        let (mut app, field, save) = settings_with_size_selected(&ctx);
        frame(&mut app, &ctx, 1, vec![egui::Event::Text("3".to_owned())]);
        frame(&mut app, &ctx, 1, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
        frame(&mut app, &ctx, 1, vec![]);
        assert_eq!(app.inputs.get(&field), "10");
        frame(&mut app, &ctx, 1, click(save, egui::PointerButton::Primary).to_vec());
        assert_eq!((app.windows.len(), app.settings.get("fontSize")), (1, 10));
    }

    #[test]
    fn what_is_typed_just_before_a_click_counts() {
        let ctx = Context::default();
        let (mut app, _, save) = settings_with_size_selected(&ctx);
        let mut events = vec![egui::Event::Text("12".to_owned())];
        events.extend(click(save, egui::PointerButton::Primary));
        frame(&mut app, &ctx, 1, events);
        assert_eq!((app.windows.len(), app.settings.get("fontSize")), (1, 12));
    }

    /// A click into the field, everything selected, and another number from the clipboard.
    #[test]
    fn a_number_can_be_pasted_right_after_the_window_opened() {
        let ctx = Context::default();
        let (mut app, _, save) = settings_with_size_selected(&ctx);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, app.windows[1].1.as_ref().unwrap().size())), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| app.show(ui, 1));
        output.textures_delta.clear();
        let field = output.platform_output.ime.expect("a field with the focus").rect.center();
        let [to, press, release] = click(field, egui::PointerButton::Primary);
        let (all, paste) = (key(egui::Key::A, egui::Modifiers::COMMAND), egui::Event::Paste("12".to_owned()));
        // The events of each frame: how a fast computer gets them, a slow one, and one that is slow only at first.
        let ways = [
            vec![vec![to.clone()], vec![press.clone()], vec![release.clone()], vec![all.clone()], vec![paste.clone()]],
            vec![vec![to.clone(), press.clone(), release.clone(), all.clone(), paste.clone()]],
            vec![vec![to.clone(), press.clone()], vec![release.clone(), all.clone(), paste.clone()]],
            vec![vec![to.clone(), press.clone(), release.clone(), all.clone()], vec![paste.clone()]],
            vec![vec![to, press, release], vec![all, paste]],
        ];
        for (way, before, was_active) in (0..ways.len()).flat_map(|way| [(way, 0, true), (way, 0, false), (way, 1, true), (way, 1, false), (way, 5, false)]) {
            let ctx = Context::default();
            let mut app = App::new(&ctx);
            app.settings.set("fontSize", 14);
            frame(&mut app, &ctx, 0, vec![]);
            app.open(Popup::SystemSetting);
            for _ in 0..before {
                frame(&mut app, &ctx, 1, vec![egui::Event::WindowFocused(was_active)]);
            }
            for (index, events) in ways[way].iter().enumerate() {
                let active = (index == 0).then_some(egui::Event::WindowFocused(true));
                frame(&mut app, &ctx, 1, active.into_iter().chain(events.iter().cloned()).collect());
            }
            frame(&mut app, &ctx, 1, vec![]);
            frame(&mut app, &ctx, 1, click(save, egui::PointerButton::Primary).to_vec());
            assert_eq!((app.windows.len(), app.settings.get("fontSize")), (1, 12), "way {way}, {before} frames before, active {was_active}");
        }
    }

    #[test]
    fn a_message_has_a_size_only_when_the_user_chose_one() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.enter_server(1);
        app.close_popups();
        let mut written = |choice: Option<f32>| {
            if choice.is_some() {
                app.inputs.change_look("message", |look| look.size = choice);
            }
            app.inputs.focus("message");
            frame(&mut app, &ctx, 0, vec![]);
            frame(&mut app, &ctx, 0, vec![egui::Event::Text("hi".to_owned())]);
            crate::text::rich::to_html(&app.inputs.rich("message"))
        };
        let first = written(None);
        assert!(first.contains("hi") && !first.contains("font-size"), "{first}");
        assert!(written(Some(12.0)).contains("font-size: 12px"));
    }

    #[test]
    fn escape_closes_a_menu_and_does_nothing_else_then() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.enter_server(1);
        app.close_popups();
        // What is left of the key leads to the newest message.
        let is_left = |app: &mut App| {
            frame(app, &ctx, 0, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
            ctx.input(|i| i.key_pressed(egui::Key::Escape))
        };
        assert!(is_left(&mut app));
        frame(&mut app, &ctx, 0, click(egui::pos2(500.0, 400.0), egui::PointerButton::Secondary).to_vec());
        assert!(app.win().menu.is_some());
        assert!(!is_left(&mut app));
        assert!(app.win().menu.is_none());
        app.win().set("widgets", 1);
        assert!(!is_left(&mut app));
        assert!(!app.win().is("widgets"));
        assert!(is_left(&mut app));
    }

    #[test]
    fn escape_gives_a_hot_key_its_usual_key() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.settings.set_text("hotKeyOpenMainWindow", "x");
        app.open_at(Popup::SystemSetting, 4);
        app.windows[1].0.set("listening", 2);
        frame(&mut app, &ctx, 1, vec![]);
        frame(&mut app, &ctx, 1, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        let Draft::Settings(settings) = &app.windows[1].0.draft else { panic!("no settings") };
        assert_eq!(settings.text("hotKeyOpenMainWindow"), "F1");
        assert!(!app.windows[1].0.is("listening"));
    }

    #[test]
    fn a_second_window_waits_until_the_main_one_is_there() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.open(Popup::AboutUs);
        // The first frame comes late when the computer is slow.
        let mut is_shown = |now: f64| {
            draw(&mut app, &ctx, now);
            app.windows[1].0.was_shown
        };
        assert_eq!([7.0, 7.2, 7.4, 7.6].map(&mut is_shown), [false, false, false, true]);
    }

    #[test]
    fn a_new_window_is_drawn_more_than_once_without_anything_happening() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.go(&ctx, Screen::Home);
        assert!((0..9).all(|step| draw(&mut app, &ctx, 7.0 + f64::from(step) / 10.0)));
    }

    #[test]
    fn the_frame_of_the_main_window_does_not_cover_a_video() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.enter_server(1);
        app.close_popups();
        app.store.channel = app.store.channels.iter().find(|channel| channel.announcement.contains("<yt")).unwrap().id;
        draw(&mut app, &ctx, 7.0);
        let place = &app.windows[0].0.dom.places[0];
        assert!(place.visible.is_positive() && !app.is_maximized);
        assert!(place.covers.is_empty(), "{:?}", place.covers);
    }

    #[test]
    fn what_was_changed_is_there_after_a_restart() {
        let folder = std::env::temp_dir().join(format!("ricecall-rust-test-{}", std::process::id()));
        storage::TEST_FOLDER.set(Some(folder.clone()));
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.restore(&ctx);
        assert!(app.popups().next().is_some(), "the first start shows the disclaimer");
        app.save();
        assert!(!folder.exists(), "nothing changed, so nothing is written");

        app.set_locale(&ctx, "pt-BR");
        let mut settings = app.settings.clone();
        settings.set("fontSize", 15);
        settings.set("closeToTray", 1);
        app.apply_settings(&ctx, settings);
        let picture = crate::assets::add(image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255])));
        let own = theme::Theme { main: theme::rgb(0x91b719), secondary: theme::rgb(0xffffff), header: theme::Header::Image(picture) };
        app.themes.insert(0, own.clone());
        theme::set(own.clone());
        app.is_disclaimer_hidden = true;
        let place = Place { bounds: Rect::from_min_size(egui::pos2(40.0, 50.0), vec2(1000.0, 700.0)), is_maximized: true };
        app.place = Some(place);
        app.save();

        i18n::set_locale("en-US");
        theme::set(Default::default());
        crate::assets::forget_own();
        let mut app = App::new(&ctx);
        app.restore(&ctx);
        assert_eq!(i18n::locale(), "pt-BR");
        assert_eq!((app.settings.get("fontSize"), app.settings.get("closeToTray")), (15, 1));
        assert!(theme::current() == own && app.themes == [own]);
        assert_eq!(app.place, Some(place));
        assert!(app.popups().next().is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
