//! What the App does with Main Service: signing in, reading, and the events that open or play something.

use std::sync::mpsc::TryRecvError;

use eframe::egui::Context;
use serde_json::{Value, json};

use super::{APP_VERSION, Incoming, Link, Signal, http::{Address, Failure, user_id_of}};
use crate::{
    app::{App, Screen},
    assets,
    audio::Sound,
    data::{Found, History, Id, Relation, Server, SharedServers, Store, live::{List, Part}, permission, wire},
    i18n,
    keys::Keys,
    popups::{DialogKind, Popup},
    text::{invites, rich},
    voice::Speaker,
};

/// How long the service may take to let the user into a voice group.
const ENTER_SECONDS: f64 = 15.0;
/// How long reading the voice group may take then. That is longer than all its tries.
const READ_SERVER_SECONDS: f64 = 70.0;
/// Announcements, notices and recommended voice groups are read again after this time.
const NEWS_SECONDS: f64 = 600.0;
/// The App waits this long after a lost connection before it says so.
const OFFLINE_SECONDS: f64 = 30.0;
/// The pause between two searches while the user types.
const SEARCH_PAUSE: f64 = 0.5;

/// The messages with which the service refuses to let the user into a voice group.
const REFUSALS: [&str; 7] = [
    "message:server-is-blocked",
    "message:blocked-by-server",
    "message:not-receive-application",
    "message:connect-server-failed",
    "message:data-not-found",
    "message:invalid-request",
    "message:socket-error",
];

type Query = Vec<(&'static str, String)>;

impl App {
    /// From now on the App signs in to this service instead of showing made-up data.
    pub fn use_service(&mut self, address: Address) {
        self.address = Some(address);
        self.remembered = std::mem::take(&mut self.from_file);
        self.keys = Keys::of_system();
        self.store = Store::signed_out(std::mem::take(&mut self.store));
        self.inputs.set("signature", "");
        self.fill_login();
    }

    // Signing in and out

    pub fn log_in(&mut self, ctx: &Context) {
        let Some(address) = self.address.clone() else { return };
        let (account, password) = (self.inputs.get("login/account").trim().to_owned(), self.inputs.get("login/password").to_owned());
        let body = json!({ "account": account, "password": password, "version": APP_VERSION });
        let (link, inbox) = Link::new(address, ctx);
        link.post("/account/login", body, move |app, answer| match answer {
            Ok(data) => {
                let (keys, is_auto_login) = (app.keys, app.main_window().is("auto-login"));
                if app.main_window().is("remember") {
                    app.remembered.keep(&account, &password, is_auto_login, keys);
                } else {
                    app.remembered.forget(&account);
                }
                app.remembered.last = account;
                app.inputs.set("login/password", "");
                app.start_session(&data);
            }
            Err(failure) => app.end_session(Some(&failure)),
        });
        self.store = Store::for_service(link, std::mem::take(&mut self.store));
        self.inbox = Some(inbox);
        self.screen = Screen::LoggingIn;
    }

    /// Goes on with the login of the last time, if there is one. The login page can be used in the meantime.
    pub fn log_in_again(&mut self, ctx: &Context) {
        let Some(address) = self.address.clone() else { return };
        let Some((_, token)) = self.remembered.session.clone().filter(|(server, _)| *server == address.to_string()) else {
            self.remembered.session = None;
            return;
        };
        let (link, inbox) = Link::new(address, ctx);
        link.post("/token/verify", json!({ "token": token, "version": APP_VERSION }), |app, answer| match answer {
            Ok(data) => {
                app.screen = Screen::LoggingIn;
                app.start_session(&data);
            }
            Err(failure) => {
                if failure.ends_login() {
                    app.remembered.session = None;
                }
                app.end_session(Some(&failure).filter(|failure| !failure.is_session()));
            }
        });
        self.store = Store::for_service(link, std::mem::take(&mut self.store));
        self.inbox = Some(inbox);
    }

    /// Writes down the token that is valid now; the service may have changed it.
    pub fn note_session(&mut self) {
        let Some(live) = &self.store.live else { return };
        let token = live.link.service.token();
        if !token.is_empty() {
            self.remembered.session = Some((live.link.service.base.clone(), token));
        }
    }

    fn start_session(&mut self, data: &Value) {
        let token = data["token"].as_str().unwrap_or_default();
        self.store.set_user(json!({ "userId": user_id_of(token) }));
        if let Some(live) = &mut self.store.live {
            self.muted = self.muted_names.iter().map(|name| live.ids.number(name)).collect();
            *live.link.service.token.lock().unwrap() = token.to_owned();
            live.link.connect();
        }
        self.save_soon();
    }

    pub fn log_out(&mut self, ctx: &Context, why: Option<&Failure>) {
        self.note_session();
        if let Some(live) = self.store.live.take() {
            // A login that was refused was no session, and the one of the last time is still good.
            if !live.link.service.token().is_empty() {
                self.remembered.session = None;
                self.fill_login();
                self.save_soon();
            }
            live.link.leave(false);
            self.voice.leave();
            (self.entered, self.news_at) = (None, 0.0);
            // Whoever signs in next starts online, too.
            (self.is_idle, self.is_status_chosen, self.known_status) = (false, false, None);
            self.muted.clear();
            self.awaited.clear();
            self.unanswered.clear();
            self.inbox = None;
            self.store = Store::signed_out(std::mem::take(&mut self.store));
            // The numbers in it were those of the session.
            invites::forget();
        }
        assets::forget_missing();
        self.joining = None;
        self.offline_since = None;
        self.go(ctx, Screen::Login);
        if let Some(failure) = why {
            self.show_failure(failure);
        }
    }

    fn end_session(&mut self, why: Option<&Failure>) {
        if let Some(ctx) = self.store.live.as_ref().map(|live| live.link.ctx().clone()) {
            self.log_out(&ctx, why);
        }
    }

    pub fn register(&mut self, ctx: &Context) {
        let Some(address) = self.address.clone() else { return };
        let field = |name: &str| self.inputs.get(&format!("register/{name}")).trim().to_owned();
        let email = field("email");
        let body = json!({ "account": field("account"), "password": self.inputs.get("register/password"), "name": field("name"), "email": email, "locale": i18n::locale() });
        let (link, inbox) = Link::new(address, ctx);
        self.is_registering = true;
        link.post("/account/register", body, move |app, answer| {
            app.is_registering = false;
            match answer {
                Ok(_) => app.open(Popup::confirm(i18n::tf("message:register-success", &[&email]), |app| app.screen = Screen::Login)),
                Err(failure) => app.show_failure(&failure),
            }
        });
        self.inbox = Some(inbox);
    }

    /// Tells the service that the program ends.
    pub fn say_goodbye(&mut self) {
        if let Some(live) = self.store.live.take() {
            live.link.leave(true);
        }
    }

    pub fn is_offline(&self) -> bool {
        self.offline_since.is_some_and(|since| self.now - since > OFFLINE_SECONDS)
    }

    // What arrives

    /// Handles everything that came since the last frame.
    pub fn receive(&mut self) {
        if self.inbox.is_none() {
            self.load_invited();
        }
        // A handler may end the session and with it the inbox.
        while let Some(inbox) = &self.inbox {
            match inbox.try_recv() {
                Ok(Incoming::Then(then)) => then(self),
                Ok(Incoming::Signal(signal)) => self.on_signal(signal),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        self.load_history();
        self.load_invited();
        if let Some(live) = &self.store.live {
            for address in assets::wanted() {
                live.link.run({ let address = address.clone(); move |service| service.file(&address) }, move |app, data| {
                    app.has_new_pictures |= rich::is_in_editor(&address);
                    assets::put(address, data);
                });
            }
        }
    }

    fn on_signal(&mut self, signal: Signal) {
        match signal {
            Signal::Connected => {
                if self.offline_since.take().is_some() {
                    self.awaited = vec!["user", "userUpdate"];
                }
                self.load_user();
            }
            Signal::Disconnected => {
                self.offline_since = Some(self.offline_since.unwrap_or(self.now));
                self.awaited.clear();
            }
            Signal::Latency(latency) => self.store.latency = latency,
            Signal::Refused(failure) => self.end_session(Some(&failure)),
            Signal::Event(name, payloads) => self.on_event(&name, &payloads),
        }
    }

    fn on_event(&mut self, name: &str, payloads: &[Value]) {
        let first = payloads.first().unwrap_or(&Value::Null);
        match name {
            "joinSfuChannel" => {
                let asker = self.store.live.as_ref().and_then(|live| live.link.asker());
                if let (Some(asker), Some(channel)) = (asker, first["channelId"].as_str()) {
                    let speakers = first["producers"].as_array().map(|producers| producers.iter().map(speaker).collect());
                    self.voice.enter(asker, channel, self.own_id(), speakers);
                }
            }
            "leaveSfuChannel" => self.voice.leave(),
            "sfuProducerAdd" => self.voice.add(speaker(first)),
            "sfuProducerRemove" => self.voice.remove(first["producerId"].as_str().unwrap_or_default()),
            "tokenUpdate" => {
                if let (Some(live), Some(token)) = (&self.store.live, first["token"].as_str()) {
                    *live.link.service.token.lock().unwrap() = token.to_owned();
                    self.save_soon();
                }
            }
            "error" => {
                let failure = Failure::from_body(first["status"].as_u64().unwrap_or(500) as u16, first);
                self.switching = None;
                self.refuse_entry(&failure.message);
                self.show_failure(&failure);
            }
            "openPopup" => payloads.iter().for_each(|popup| self.open_requested(popup)),
            "playSound" => payloads.iter().filter_map(|name| Sound::by_name(name.as_str()?)).for_each(|sound| self.play(sound)),
            "directMessage" | "shakeWindow" => {
                self.store.receive(name, payloads);
                for payload in payloads {
                    let with = self.show_message_from(payload);
                    if name == "shakeWindow" {
                        self.shake(with);
                    }
                }
            }
            "userUpdate" => {
                let (before, signature) = (self.store.server, self.store.user.signature.clone());
                self.store.receive(name, payloads);
                if self.store.user.signature != signature {
                    self.inputs.set("signature", self.store.user.signature.clone());
                }
                if payloads.iter().any(|payload| payload["update"].get("currentChannelId").is_some_and(Value::is_null)) {
                    self.voice.leave();
                }
                self.let_in(payloads);
                if self.store.server != before {
                    self.changed_server();
                }
                if !self.reached("userUpdate") && self.store.server != before {
                    self.load_server();
                }
            }
            _ => {
                self.store.receive(name, payloads);
                if matches!(name, "friendAdd" | "friendUpdate") {
                    self.load_places_of_friends();
                }
                // The announcement may be new.
                if name == "serverUpdate" && self.entered.is_some() {
                    self.entered_server();
                }
            }
        }
    }

    /// The service only asks for dialogs and for the application to become a member.
    fn open_requested(&mut self, popup: &Value) {
        let data = &popup["initialData"];
        let message = data["message"].as_str().unwrap_or_default();
        self.refuse_entry(message);
        let text = wire::notice(message, &data["parameter"], true);
        match popup["type"].as_str().unwrap_or_default() {
            "applyMember" => {
                let server = data["serverId"].as_str().unwrap_or_default().to_owned();
                if let Some(live) = &mut self.store.live {
                    let id = live.ids.number(&server);
                    self.end_entry(|(entry, _)| *entry == id);
                }
                self.load_server_card(server.clone(), move |app| {
                    if let Some(live) = &mut app.store.live {
                        let id = live.ids.number(&server);
                        app.open(Popup::MembersOnlyServer(id));
                    }
                });
            }
            // Someone signed in elsewhere, or the account was suspended: this session is over.
            _ if popup["id"] == "logout" => {
                self.end_session(None);
                self.open(Popup::dialog(DialogKind::Alert, text));
            }
            "dialogSuccess" => self.open(Popup::dialog(DialogKind::Success, text)),
            "dialogError" => self.open(Popup::dialog(DialogKind::Error, text)),
            _ => self.open(Popup::dialog(DialogKind::Alert, text)),
        }
    }

    /// Opens the window of the conversation, without taking the keyboard away from what the user does.
    fn show_message_from(&mut self, message: &Value) -> Id {
        let sender = &message["sender"];
        let Some(live) = &mut self.store.live else { return 0 };
        let me = live.own("userId");
        let with = live.ids.number(crate::data::live::partner(message, &me));
        if sender["userId"].as_str().is_some_and(|id| id != me) && self.store.user_by_id(with).is_none() {
            self.store.remember(sender);
        }
        if with != 0 {
            self.open_behind(Popup::DirectMessage(with));
        }
        with
    }

    pub fn show_failure(&mut self, failure: &Failure) {
        if failure.is_session() && self.store.is_live() {
            return self.end_session(Some(failure));
        }
        let mut parameter = failure.data.clone();
        parameter["seconds"] = failure.data["retryAfterSeconds"].clone();
        self.open(Popup::dialog(DialogKind::Error, wire::notice(&failure.message, &parameter, true)));
    }

    /// Says that a request was sent. The service says it by itself.
    pub fn say_sent(&mut self, message: &str) {
        if !self.store.is_live() {
            self.open(Popup::dialog(DialogKind::Success, message));
        }
    }

    // Voice groups

    /// Asks the service to let the user in. What follows is a new current voice group, a dialog or an error.
    pub fn ask_to_enter(&mut self, id: Id) {
        self.store.join_server(id);
        let entry = (id, self.now + ENTER_SECONDS);
        self.unanswered.push(entry);
        self.joining = Some(entry);
    }

    pub fn give_up_entering(&mut self) {
        self.show_failure(&Failure::no_answer("message:connect-server-failed"));
    }

    /// Finds the oldest question for entering like this and takes it as answered. The window goes when it waits for that one.
    fn end_entry(&mut self, is_it: impl Fn(&(Id, f64)) -> bool) -> Option<(Id, f64)> {
        self.unanswered.retain(|(_, until)| *until > self.now);
        let entry = self.unanswered.remove(self.unanswered.iter().position(is_it)?);
        self.joining.take_if(|joining| *joining == entry)
    }

    /// A refusal does not name the voice group, so it belongs to the oldest question.
    fn refuse_entry(&mut self, message: &str) {
        if REFUSALS.contains(&message) {
            self.end_entry(|_| true);
        }
    }

    /// Goes on waiting, now for what the voice group is like, when the service has let the user in.
    fn let_in(&mut self, updates: &[Value]) {
        for update in updates {
            let Some(server) = update["update"]["currentServerId"].as_str() else { continue };
            let id = self.store.live.as_mut().map_or(0, |live| live.ids.number(server));
            if let Some((id, _)) = self.end_entry(|(entry, _)| *entry == id)
                && self.entered.as_ref().is_none_or(|(entered, _)| *entered != id)
            {
                self.joining = Some((id, self.now + READ_SERVER_SECONDS));
            }
        }
    }

    /// Forgets what the App knows about the last voice group.
    fn changed_server(&mut self) {
        self.store.clear_server();
        self.open_channels();
        self.inputs.set("message", "");
        if self.store.server.is_none() {
            self.entered = None;
            self.screen = Screen::Home;
        }
    }

    // Reading

    /// Reads from the service. A failure that ends the session leads to the login; others only leave a gap.
    fn read(&mut self, path: &'static str, query: Query, then: impl FnOnce(&mut App, Value) + Send + 'static) {
        let Some(live) = &self.store.live else { return };
        live.link.get(path, query, move |app, answer| match answer {
            Ok(value) => then(app, value),
            Err(failure) if failure.is_session() => app.end_session(Some(&failure)),
            Err(failure) => eprintln!("{path}: {} {}", failure.status, failure.message),
        });
    }

    /// Reads a part of the store. Without an answer it stays as it is.
    fn read_part(&mut self, part: Part, path: &'static str, query: Query, then: impl FnOnce(&mut App) + Send + 'static) {
        let question = self.store.ask_for(part);
        let Some(live) = &self.store.live else { return };
        live.link.get(path, query, move |app, answer| match answer {
            Ok(value) => {
                if app.store.answer(part, question, value) {
                    then(app);
                }
            }
            Err(failure) if failure.is_session() => app.end_session(Some(&failure)),
            Err(failure) => {
                app.store.no_answer(part, question);
                eprintln!("{path}: {} {}", failure.status, failure.message);
            }
        });
    }

    fn read_list(&mut self, list: List, path: &'static str, query: Query) {
        self.read_part(Part::Of(list), path, query, move |app| {
            if list == List::Friends {
                app.load_places_of_friends();
            }
        });
    }

    fn own_id(&self) -> String {
        self.store.live.as_ref().map(|live| live.own("userId")).unwrap_or_default()
    }

    /// The id as the service knows it.
    fn name_of(&self, id: Id) -> String {
        self.store.live.as_ref().map_or("", |live| live.ids.name(id)).to_owned()
    }

    /// The first thing after connecting, also after the connection was lost.
    fn load_user(&mut self) {
        let (me, question) = (self.own_id(), self.store.ask_for(Part::User));
        let Some(live) = &self.store.live else { return };
        live.link.get("/user", vec![("userId", me)], move |app, answer| match answer {
            Ok(user) if user.is_object() => app.show_user(question, user),
            Ok(_) => app.end_session(Some(&Failure::no_answer("message:data-not-found"))),
            // Without a user there is nothing to show.
            Err(failure) if app.screen == Screen::LoggingIn => app.end_session(Some(&failure)),
            Err(failure) => app.show_failure(&failure),
        });
    }

    fn show_user(&mut self, question: u64, user: Value) {
        let before = self.store.server;
        if !self.store.answer(Part::User, question, user) {
            return;
        }
        self.inputs.set("signature", self.store.user.signature.clone());
        if self.screen == Screen::LoggingIn
            && let Some(ctx) = self.store.live.as_ref().map(|live| live.link.ctx().clone())
        {
            self.go(&ctx, Screen::Home);
        }
        if self.store.server != before {
            self.changed_server();
        }
        // After a lost connection the service first has to let this one into the rooms, or the lists would miss what changes before that.
        if self.awaited.is_empty() {
            self.load_lists();
        } else if !self.reached("user") && self.store.server != before {
            self.load_server();
        }
    }

    /// Reads everything again when this was the last thing to wait for after a lost connection.
    fn reached(&mut self, step: &str) -> bool {
        let count = self.awaited.len();
        self.awaited.retain(|awaited| *awaited != step);
        let is_last = count > 0 && self.awaited.is_empty();
        if is_last {
            self.load_lists();
        }
        is_last
    }

    fn load_lists(&mut self) {
        let me = || self.own_id();
        let lists = [
            (List::Servers, "/servers", vec![("userId", me())]),
            (List::Friends, "/friends", vec![("userId", me())]),
            (List::FriendGroups, "/friend-groups", vec![("userId", me())]),
            (List::Activities, "/friend-activities", vec![("userId", me())]),
            (List::FriendApplications, "/friend-applications", vec![("receiverId", me())]),
            (List::Invitations, "/member-invitations", vec![("receiverId", me())]),
        ];
        for (list, path, query) in lists {
            self.read_list(list, path, query);
        }
        if self.store.server.is_some() {
            self.load_server();
        }
    }

    /// Reads what the service tells everybody in this part of the world.
    pub fn load_news(&mut self) {
        self.news_at = self.now + NEWS_SECONDS;
        let region = || vec![("region", i18n::system_locale().to_owned())];
        self.read_list(List::Announcements, "/announcements", region());
        self.read_list(List::Notifications, "/notifications", region());
        self.read("/recommend-servers", region(), |app, servers| app.store.set_recommended(servers));
    }

    /// Reads the voice group the user is in now.
    fn load_server(&mut self) {
        let Some(id) = self.store.server else { return };
        let (me, server) = (self.own_id(), self.name_of(id));
        let both = || vec![("userId", me.clone()), ("serverId", server.clone())];
        let one = || vec![("serverId", server.clone())];
        let question = self.store.ask_for(Part::CurrentServer);
        if let Some(live) = &self.store.live {
            live.link.get("/server", both(), move |app, answer| app.show_server(id, question, answer));
        }
        self.read_list(List::Channels, "/channels", both());
        self.read_list(List::Members, "/server-online-members", one());
    }

    fn show_server(&mut self, id: Id, question: u64, answer: Result<Value, Failure>) {
        let answer = answer.and_then(|value| if value.is_object() { Ok(value) } else { Err(Failure::no_answer("message:connect-server-failed")) });
        let is_awaited = self.joining.is_some_and(|(joining, _)| joining == id);
        match answer {
            Ok(value) => {
                if !self.store.answer(Part::CurrentServer, question, value) {
                    return;
                }
                self.joining.take_if(|_| is_awaited);
                self.entered_server();
                // The service shows them only to those who may answer them.
                if self.store.current_server().permission >= permission::SERVER_ADMIN {
                    self.read_list(List::MemberApplications, "/member-applications", vec![("serverId", self.name_of(id))]);
                }
            }
            Err(failure) if failure.is_session() => self.end_session(Some(&failure)),
            Err(failure) => {
                self.store.no_answer(Part::CurrentServer, question);
                if is_awaited {
                    self.joining = None;
                    self.show_failure(&failure);
                }
            }
        }
    }

    /// Name and picture of a voice group that is in none of the user's lists.
    fn load_server_card(&mut self, server: String, then: impl FnOnce(&mut App) + Send + 'static) {
        self.read("/server", vec![("serverId", server)], |app, value| {
            if value.is_object() {
                app.store.put_all(List::OtherServers, json!([value]));
                then(app);
            }
        });
    }

    fn load_places_of_friends(&mut self) {
        let mut unknown: Vec<Id> = self.store.friends.iter().filter_map(|friend| friend.server).filter(|id| self.store.server_by_id(*id).is_none()).collect();
        unknown.sort_unstable();
        unknown.dedup();
        for id in unknown {
            self.load_server_card(self.name_of(id), |_| {});
        }
    }

    fn know_user(&mut self, id: Id) {
        self.read("/user", vec![("userId", self.name_of(id))], |app, user| {
            if user.is_object() {
                app.store.remember(&user);
            }
        });
    }

    /// Reads what a popup shows and the App does not have yet.
    pub fn load_for(&mut self, popup: &Popup, window: u64) {
        if !self.store.is_live() {
            return;
        }
        let server = self.store.server.map(|id| self.name_of(id)).unwrap_or_default();
        match *popup {
            Popup::ServerSetting(id) => {
                self.store.expect_roster(Some(id), None);
                let about = || vec![("serverId", self.name_of(id))];
                let (members, applications) = (about(), about());
                self.read_list(List::ServerRoster, "/server-members", members);
                if self.store.server_by_id(id).is_some_and(|server| server.permission >= permission::SERVER_ADMIN) {
                    self.read_list(List::RosterApplications, "/member-applications", applications);
                }
            }
            Popup::ChannelSetting(id) => {
                let channel = self.name_of(id);
                self.store.expect_roster(None, Some(id));
                self.read_list(List::ChannelRoster, "/channel-members", vec![("serverId", server), ("channelId", channel)]);
            }
            Popup::UserInfo(id) => {
                if id != self.store.user.id {
                    self.know_user(id);
                }
                self.read("/shared-servers", vec![("userId", self.name_of(id))], move |app, lists| {
                    let Some(live) = &mut app.store.live else { return };
                    let mut list = |name: &str| lists[name].as_array().map(|servers| servers.iter().map(|server| wire::server(&mut live.ids, server)).collect());
                    let shared = SharedServers { recent: list("recentServers"), joined: list("joinedServers"), favorite: list("favoriteServers") };
                    app.store.shared.insert(id, shared);
                });
            }
            Popup::DirectMessage(id) => {
                self.store.mark_stranger(id);
                if self.store.user_by_id(id).is_none() {
                    self.know_user(id);
                }
            }
            Popup::ChatHistory(id) if id != 0 && self.store.user_by_id(id).is_none() => self.know_user(id),
            Popup::ApplyFriend(id) => {
                if self.store.user_by_id(id).is_none() {
                    self.know_user(id);
                }
                let query = vec![("senderId", self.own_id()), ("receiverId", self.name_of(id))];
                self.read_note("/friend-application", query, window, move |store, text| match text {
                    Some(text) => drop(store.asked.insert(id, text)),
                    None => drop(store.asked.remove(&id)),
                });
            }
            Popup::InviteMember(id) => {
                let server = self.here();
                let query = vec![("receiverId", self.name_of(id)), ("serverId", self.name_of(server))];
                self.read_note("/member-invitation", query, window, move |store, text| match text {
                    Some(text) => drop(store.invited.insert((server, id), text)),
                    None => drop(store.invited.remove(&(server, id))),
                });
            }
            Popup::ApplyMember(id) => {
                let query = vec![("serverId", self.name_of(id)), ("userId", self.own_id())];
                self.read_note("/member-application", query, window, move |store, text| match text {
                    Some(text) => drop(store.applied.insert(id, text)),
                    None => drop(store.applied.remove(&id)),
                });
            }
            _ => {}
        }
    }

    /// Reads an application or invitation of the user and hands its text to `keep`, or `None` when there is none. The popup shows it, too.
    fn read_note(&mut self, path: &'static str, query: Query, window: u64, keep: impl FnOnce(&mut Store, Option<String>) + Send + 'static) {
        self.read(path, query, move |app, note| {
            let text = note.is_object().then(|| note["description"].as_str().unwrap_or_default().to_owned());
            if let Some(text) = &text {
                app.inputs.set(format!("{window}/text"), text.clone());
            }
            keep(&mut app.store, text);
        });
    }

    // Searching

    /// Looks for voice groups with the typed text, at most twice a second. `is_silent` keeps a failure to itself.
    pub fn search_servers(&mut self, is_silent: bool) {
        if self.search_at.is_some() {
            return;
        }
        let query = self.inputs.get("home/search").to_owned();
        if query.trim().is_empty() {
            self.store.found = Found::default();
            return;
        }
        self.search_at = Some(self.now + SEARCH_PAUSE);
        self.searched = query.clone();
        let Some(live) = &self.store.live else {
            let text = query.to_lowercase();
            let is_own = |server: &Server| server.is_recent || server.is_favorite || server.permission > permission::GUEST;
            let fits = self.store.servers.iter().filter(|server| server.name.to_lowercase().contains(&text) || server.display_id.contains(&text));
            let results = fits.map(|server| (server.id, [server.display_id.clone(), String::new()], is_own(server))).collect();
            self.store.found = Found::new(&query, results);
            return;
        };
        live.link.get("/server/search", vec![("query", query.clone())], move |app, answer| app.show_found_servers(&query, answer, is_silent));
    }

    fn show_found_servers(&mut self, query: &str, answer: Result<Value, Failure>, is_silent: bool) {
        // The user has typed something else since.
        if self.inputs.get("home/search") != query {
            return;
        }
        self.store.found = Found::default();
        match answer {
            Ok(servers) => self.store.set_found(query, servers),
            Err(failure) if failure.is_session() => self.end_session(Some(&failure)),
            Err(failure) if !is_silent => self.show_failure(&failure),
            Err(_) => {}
        }
    }

    /// Looks for the voice groups that invitations on the screen lead into.
    fn load_invited(&mut self) {
        for number in invites::wanted() {
            if !self.store.is_live() {
                let server = self.store.servers.iter().find(|server| server.display_id == number);
                invites::put(number, server.map(|server| (server.id, server.name.clone())));
                continue;
            }
            self.read("/server/search", vec![("query", number.clone())], move |app, servers| {
                let Some(live) = &mut app.store.live else { return };
                let found = servers.get(0).map(|server| wire::server(&mut live.ids, server));
                invites::put(number, found.as_ref().map(|server| (server.id, server.name.clone())));
                if let (Some(server), Some(entry)) = (found, servers.get(0))
                    && app.store.server_by_id(server.id).is_none()
                {
                    app.store.put_all(List::OtherServers, json!([entry]));
                }
            });
        }
    }

    /// The pause after a search is over: looks for what was typed since.
    pub fn search_again(&mut self) {
        self.search_at = None;
        if self.inputs.get("home/search") != self.searched {
            self.search_servers(false);
        }
    }

    pub fn end_search(&mut self) {
        self.inputs.set("home/search", "");
        self.store.found = Found::default();
    }

    /// Enters a voice group that was found. The text stays.
    pub fn enter_found(&mut self, id: Id) {
        if self.joining.is_none() && self.store.server != Some(id) {
            self.join_server(id);
            self.store.found = Found::default();
        }
    }

    /// Looks for a user to add as a friend; the window stays open when there is none.
    pub fn search_user(&mut self, query: String) {
        let window = self.win().id;
        let Some(live) = &self.store.live else { return };
        live.link.get("/user/search", vec![("query", query)], move |app, answer| match answer {
            Ok(users) => {
                let found = users.get(0).map(|user| app.store.remember(user));
                app.show_found_user(window, found);
            }
            Err(failure) => app.show_failure(&failure),
        });
    }

    pub fn show_found_user(&mut self, window: u64, found: Option<Id>) {
        let is_friend = |id: Id| self.store.friend(id).is_some_and(|friend| friend.relation == Relation::Friend);
        let error = match found {
            None => 1,
            Some(id) if id == self.store.user.id => 3,
            Some(id) if is_friend(id) => 2,
            Some(id) => {
                self.close_window(window);
                return self.open(Popup::ApplyFriend(id));
            }
        };
        if let Some(window) = self.window_mut(window) {
            window.set("error", error);
        }
    }

    /// Reads another page of old messages when the choice in that window changed.
    fn load_history(&mut self) {
        if !self.store.is_live() {
            return;
        }
        let wanted = self.popups().find(|(_, popup)| matches!(popup, Popup::ChatHistory(_))).map(|(window, _)| crate::popups::chat_history::Wanted::of(self, window));
        let Some(wanted) = wanted else {
            self.store.history = None;
            return;
        };
        let question = format!("{wanted:?}");
        if self.store.history.as_ref().is_some_and(|history| history.question == question) {
            return;
        }
        self.store.history = Some(History { question: question.clone(), ..Default::default() });
        let mut query = vec![("page", wanted.page.to_string()), ("sinceMs", (wanted.since * 1000).to_string()), ("keyword", wanted.keyword)];
        let path = if wanted.is_channel {
            let Some(server) = self.store.server else { return };
            query.extend([("serverId", self.name_of(server)), ("channelId", self.name_of(self.store.channel))]);
            "/channel-messages"
        } else {
            if wanted.target == 0 {
                return;
            }
            query.push(("targetId", self.name_of(wanted.target)));
            "/direct-messages"
        };
        self.read(path, query, move |app, page| {
            let Some(live) = &mut app.store.live else { return };
            let mut messages: Vec<_> = page["messages"].as_array().into_iter().flatten().map(|message| wire::message(&mut live.ids, message)).collect();
            messages.sort_by_key(|message| message.at);
            if app.store.history.as_ref().is_some_and(|history| history.question == question) {
                let count = |name: &str| page[name].as_u64().unwrap_or(0) as usize;
                app.store.history = Some(History { question, messages, total: count("total"), page_size: count("pageSize") });
            }
        });
    }
}

fn speaker(sound: &Value) -> Speaker {
    let text = |name: &str| sound[name].as_str().unwrap_or_default().to_owned();
    Speaker { user: text("userId"), producer: text("producerId") }
}

/// Two people on the Main Service of the test stack. The script that runs it gives the accounts, so none is written here:
/// `RICECALL_LOGINS=account:password,account:password cargo test two_people -- --ignored --nocapture`
#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, Mutex},
        thread,
        time::{Duration, Instant},
    };

    use super::*;
    use crate::{
        accounts::tests::KEYS,
        data::{Channel, EventKind, Member, Server, Status, User, Visibility, VoiceMode, permission::*, time},
        net::{
            http::{Service, tests::answer_with},
            middle::{Detour, Middleman},
            tls::{self, tests::Identity},
        },
        voice::{Frame, Hardware, Pretend, Voice, devices, recorder},
    };

    impl App {
        fn member_named(&self, name: &str) -> Option<&Member> {
            self.store.members.iter().find(|member| member.user.name == name)
        }

        #[track_caller]
        fn channel_named(&self, name: &str) -> Id {
            self.store.channels.iter().find(|channel| channel.name == name).expect(name).id
        }

        fn search_user_for_test(&mut self, number: &str) {
            self.open(Popup::SearchUser);
            self.current_for_test();
            self.search_user(number.to_owned());
        }
    }

    struct Person {
        app: App,
        start: Instant,
    }

    impl Drop for Person {
        fn drop(&mut self) {
            self.app.say_goodbye();
        }
    }

    impl Person {
        fn sign_in(login: &str) -> Self {
            Self::sign_in_at(login, "http://localhost:4500")
        }

        fn sign_in_at(login: &str, address: &str) -> Self {
            let mut person = Self::try_to_sign_in(login, address);
            person.wait("the home page", |app| app.screen == Screen::Home);
            person.wait("the own voice groups", |app| !app.store.servers.is_empty());
            // A session that ended without a word is still in its voice group for a while.
            if person.app.store.server.is_some() {
                person.app.store.leave_server();
                person.wait("being in no voice group", |app| app.store.server.is_none());
            }
            person
        }

        fn try_to_sign_in(login: &str, address: &str) -> Self {
            let (account, password) = login.split_once(':').expect("account:password");
            let ctx = Context::default();
            let mut app = App::new(&ctx);
            app.use_service(Address::parse(address).unwrap());
            app.inputs.set("login/account", account);
            app.inputs.set("login/password", password);
            app.log_in(&ctx);
            Self { app, start: Instant::now() }
        }

        fn says(&self, text: &str) -> bool {
            self.app.popups().any(|(_, popup)| popup.dialog_text().is_some_and(|said| said.contains(text)))
        }

        /// Takes in what the other person has already seen.
        fn settle(&mut self) {
            for _ in 0..10 {
                self.turn();
                thread::sleep(Duration::from_millis(10));
            }
        }

        fn turn(&mut self) {
            self.app.now = self.start.elapsed().as_secs_f64();
            self.app.receive();
            self.app.tell_voice();
        }

        /// Gives the person a pretended microphone and speaker; what they hear is kept.
        fn talk(&mut self, says: &[Frame]) -> Arc<Pretend> {
            let sound = Arc::new(Pretend { says: Mutex::new(says.to_vec()), heard: Some(Mutex::default()), ..Default::default() });
            self.app.voice = Voice::start(&Context::default(), Hardware::Pretend(sound.clone()));
            sound
        }

        /// Uploads a picture of 900 x 300 as if for a message, and returns its address.
        fn upload_picture(&mut self) -> String {
            let picture = image::RgbaImage::from_fn(900, 300, |x, y| if (x / 50 + y / 50) % 2 == 0 { image::Rgba([240, 140, 40, 255]) } else { image::Rgba([40, 110, 200, 255]) });
            self.app.send_picture("test", "sample.png".to_owned(), assets::png(&picture));
            self.wait("the uploaded picture", |app| !app.inputs.get("test").is_empty());
            let html = rich::to_html(&self.app.inputs.rich("test"));
            self.app.inputs.set("test", "");
            html.split('"').nth(1).unwrap().replace("&amp;", "&")
        }

        #[track_caller]
        fn enter(&mut self, number: &str) {
            self.wait("the own voice groups", |app| !app.store.servers.is_empty());
            self.wait("the last search", |app| app.search_at.is_none_or(|at| at < app.now));
            self.app.search_at = None;
            self.app.inputs.set("home/search", number);
            self.app.search_servers(false);
            self.wait("the voice group", |app| app.store.found.exact.is_some());
            self.app.enter_found(self.app.store.found.exact.unwrap());
            self.wait("being in the voice group", |app| app.screen == Screen::Server && app.joining.is_none() && app.store.channel_by_id(app.store.channel).is_some() && !app.store.members.is_empty());
        }

        #[track_caller]
        fn wait(&mut self, what: &str, is_there: impl Fn(&App) -> bool) {
            self.wait_long(what, 8, is_there);
        }

        #[track_caller]
        fn wait_long(&mut self, what: &str, seconds: u64, is_there: impl Fn(&App) -> bool) {
            let start = Instant::now();
            loop {
                self.turn();
                if is_there(&self.app) {
                    return println!("{:>5} ms  {}: {what}", start.elapsed().as_millis(), self.app.store.user.name);
                }
                let dialogs: Vec<String> = self.app.popups().map(|(_, popup)| popup.dialog_text().map_or_else(|| popup.title(&self.app), str::to_owned)).collect();
                assert!(start.elapsed() < Duration::from_secs(seconds), "{}: waited for {what}; open: {dialogs:?}", self.app.store.user.name);
                thread::sleep(Duration::from_millis(5));
            }
        }
    }

    /// The first one invites the other one to become a member of their voice group.
    #[track_caller]
    /// Number of the voice group the tests take place in. The first account owns it.
    fn group() -> String {
        std::env::var("RICECALL_GROUP").unwrap_or("80000001".into())
    }

    /// Only one group of the test data has channels.
    fn make_channels(owner: &mut Person) {
        for name in ["聊天", "排麥", "遊戲"] {
            let is_there = |app: &App| app.store.channels.iter().any(|channel| channel.name == name);
            if !is_there(&owner.app) {
                owner.app.store.create_channel(name.into(), None);
                owner.wait("the new channel", is_there);
            }
        }
        let is_queue = |app: &App| app.store.channels.iter().any(|channel| channel.name == "排麥" && channel.voice_mode == VoiceMode::Queue);
        if !is_queue(&owner.app) {
            let channel = owner.app.channel_named("排麥");
            let channel = owner.app.store.channel_by_id(channel).unwrap().clone();
            owner.app.store.edit_channel(Channel { voice_mode: VoiceMode::Queue, ..channel });
            owner.wait("the queue", is_queue);
        }
    }

    fn make_member(a: &mut Person, b: &mut Person) {
        if b.app.store.current_server().permission >= MEMBER {
            return;
        }
        a.settle();
        a.app.store.invite_member(a.app.here(), a.app.member_named(&b.app.store.user.name).unwrap().user.id, "回來吧");
        b.wait("the invitation", |app| !app.store.invitations.is_empty());
        b.app.store.answer_invitations(&[b.app.store.invitations[0].server], true);
        b.wait("being a member", |app| app.store.current_server().permission == MEMBER && app.store.invitations.is_empty());
    }

    // A login that is kept

    /// What the service answers with: tokens whose middle part says that the user has the id "1".
    const NEW_TOKEN: &str = r#"{"message":"","data":{"token":"h.eyJ1c2VySWQiOiIxIn0.new"}}"#;

    impl Person {
        /// On the login page of this service, with a login from the last time.
        fn come_back(address: &Address, token: Option<&str>) -> Self {
            let ctx = Context::default();
            let mut app = App::new(&ctx);
            app.from_file.session = token.map(|token| (address.to_string(), token.to_owned()));
            app.use_service(address.clone());
            app.keys = KEYS;
            app.log_in_again(&ctx);
            Self { app, start: Instant::now() }
        }

        fn log_in_as(&mut self, account: &str, password: &str) {
            self.app.inputs.set("login/account", account);
            self.app.inputs.set("login/password", password);
            self.app.log_in(&Context::default());
        }

        fn token(&mut self) -> Option<String> {
            self.app.note_session();
            self.app.remembered.session.as_ref().map(|(_, token)| token.clone())
        }

        fn dialogs(&self) -> usize {
            self.app.popups().filter(|(_, popup)| popup.dialog_text().is_some()).count()
        }
    }

    // Without a service: what the App asks for when something arrives

    /// Signed in as "me", in no voice group. The answers go nowhere.
    fn signed_in() -> App {
        let mut app = App::new(&Context::default());
        let (link, _) = Link::new(nobody(), &Context::default());
        app.store = Store::for_service(link, Store::default());
        app.store.set_user(json!({ "userId": "me" }));
        app.screen = Screen::Home;
        app
    }

    fn asked(app: &App) -> Vec<String> {
        app.store.live.as_ref().unwrap().link.asked.take()
    }

    fn hear(app: &mut App, name: &str, payload: Value) {
        app.on_signal(Signal::Event(name.to_owned(), vec![payload]));
    }

    fn read_user(app: &mut App, user: Value) {
        let question = app.store.live.as_ref().unwrap().last_question_for(Part::User);
        app.show_user(question, user);
    }

    #[test]
    fn after_a_lost_connection_the_lists_are_read_when_the_service_is_ready() {
        for is_user_first in [true, false] {
            let mut app = signed_in();
            app.on_signal(Signal::Connected);
            read_user(&mut app, json!({ "userId": "me" }));
            assert!(asked(&app).contains(&"/friends".to_owned()), "at first at once");

            app.on_signal(Signal::Disconnected);
            app.on_signal(Signal::Connected);
            let user = |app: &mut App| read_user(app, json!({ "userId": "me", "currentServerId": "s" }));
            let update = |app: &mut App| hear(app, "userUpdate", json!({ "update": { "currentServerId": "s" } }));
            assert_eq!(asked(&app), ["/user"]);
            if is_user_first { user(&mut app) } else { update(&mut app) }
            assert!(!asked(&app).contains(&"/friends".to_owned()));
            if is_user_first { update(&mut app) } else { user(&mut app) }
            let paths = asked(&app);
            for path in ["/servers", "/friends", "/member-invitations", "/server", "/channels", "/server-online-members"] {
                assert_eq!(paths.iter().filter(|asked| *asked == path).count(), 1, "{path} in {paths:?}");
            }
            assert!(!paths.contains(&"/announcements".to_owned()), "that has its own time");
        }
    }

    #[test]
    fn entering_ends_with_the_voice_group_a_refusal_or_too_late() {
        let mut app = signed_in();
        let [s, t] = ["s", "t"].map(|name| app.store.live.as_mut().unwrap().ids.number(name));
        app.now = 100.0;
        app.join_server(s);
        assert_eq!(app.joining, Some((s, 115.0)));
        // Let in: reading may take longer.
        hear(&mut app, "userUpdate", json!({ "update": { "currentServerId": "s" } }));
        assert_eq!(app.joining, Some((s, 170.0)));
        let question = app.store.live.as_ref().unwrap().last_question_for(Part::CurrentServer);
        app.show_server(s, question, Ok(json!({ "serverId": "s", "name": "S" })));
        assert_eq!((app.joining, app.screen == Screen::Server), (None, true));

        // The window is closed and another voice group is entered: the first refusal is about the first one.
        app.join_server(t);
        app.joining = None;
        app.now += 1.0;
        app.join_server(t);
        let refuse = |app: &mut App| hear(app, "error", json!({ "status": 404, "message": "message:data-not-found" }));
        refuse(&mut app);
        assert_eq!(app.joining, Some((t, 116.0)));
        refuse(&mut app);
        assert_eq!(app.joining, None);

        // The voice group cannot be read.
        app.join_server(t);
        hear(&mut app, "userUpdate", json!({ "update": { "currentServerId": "t" } }));
        let question = app.store.live.as_ref().unwrap().last_question_for(Part::CurrentServer);
        app.close_popups();
        app.show_server(t, question, Err(Failure::no_answer("message:request-timeout")));
        assert_eq!((app.joining, app.popups().count()), (None, 1));
    }

    /// After a long break only this says that the user is out of the channel.
    #[test]
    fn the_voice_ends_when_the_user_is_in_no_channel() {
        let mut app = signed_in();
        let (voice, has_ended) = Voice::watched();
        app.voice = voice;
        hear(&mut app, "userUpdate", json!({ "update": { "currentServerId": "s", "currentChannelId": "c" } }));
        hear(&mut app, "userUpdate", json!({ "update": { "name": "New" } }));
        assert!(!has_ended());
        hear(&mut app, "userUpdate", json!({ "update": { "currentServerId": null, "currentChannelId": null } }));
        assert!(has_ended());
    }

    #[test]
    fn a_search_begins_at_once_and_again_after_a_pause() {
        let ctx = Context::default();
        let mut app = signed_in();
        app.news_at = 1e9;
        app.now = 1.0;
        let mut kind = |text: &str, now: f64| {
            app.now = now;
            app.inputs.set("home/search", text);
            app.search_servers(false);
            crate::views::tick(&mut app, &ctx);
            asked(&app).len()
        };
        assert_eq!(kind("7", 1.0), 1);
        assert_eq!(kind("77", 1.2), 0);
        assert_eq!(kind("77", 1.6), 1, "what was typed during the pause");
        assert_eq!(kind("77", 2.2), 0, "nothing new");
        assert_eq!(kind("", 3.0), 0);
        // Results for something else are not shown, and a failure is told.
        let found = |id: &str| json!([{ "serverId": id, "displayId": id }]);
        app.inputs.set("home/search", "77");
        app.show_found_servers("7", Ok(found("7")), false);
        assert!(app.store.found.is_empty());
        app.show_found_servers("77", Ok(found("77")), false);
        let id = app.store.found.exact.expect("the voice group 77");
        for (is_silent, dialogs) in [(true, 0), (false, 1)] {
            app.show_found_servers("77", Err(Failure::no_answer("message:request-timeout")), is_silent);
            assert_eq!((app.popups().count(), app.store.found.is_empty()), (dialogs, true));
        }
        // Entering keeps the text.
        app.show_found_servers("77", Ok(found("77")), false);
        app.enter_found(id);
        assert!(app.joining.is_some() && app.store.found.is_empty() && app.inputs.get("home/search") == "77");
    }

    #[test]
    fn news_are_read_again_every_ten_minutes() {
        let mut app = signed_in();
        app.now = 5.0;
        app.on_signal(Signal::Connected);
        read_user(&mut app, json!({ "userId": "me" }));
        asked(&app);
        crate::views::tick(&mut app, &Context::default());
        assert_eq!(asked(&app), ["/announcements", "/notifications", "/recommend-servers"]);
        app.now += 599.0;
        crate::views::tick(&mut app, &Context::default());
        assert!(asked(&app).is_empty());
        app.now += 1.0;
        crate::views::tick(&mut app, &Context::default());
        assert_eq!(asked(&app).len(), 3);
    }

    /// A port of this computer where nobody answers.
    fn nobody() -> Address {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        Address::parse(&format!("http://127.0.0.1:{port}")).unwrap()
    }

    #[test]
    fn a_kept_login_goes_on_by_itself() {
        let (address, server) = answer_with(vec![(200, NEW_TOKEN)]);
        let mut person = Person::come_back(&address, Some("h.old.s"));
        assert!(person.app.screen == Screen::Login, "the login page can be used in the meantime");
        person.wait("the login", |app| app.screen == Screen::LoggingIn);
        assert_eq!(person.app.own_id(), "1");
        assert_eq!(person.token().as_deref(), Some("h.eyJ1c2VySWQiOiIxIn0.new"));
        let asked = server.join().unwrap();
        assert!(asked[0].starts_with("POST /token/verify ") && asked[0].contains(r#""token":"h.old.s""#) && asked[0].contains(r#""version":"0.5.3""#), "{asked:?}");
    }

    #[test]
    fn a_kept_login_that_ended_is_forgotten_without_a_word() {
        let (address, server) = answer_with(vec![(401, r#"{"message":"message:login-required"}"#)]);
        let mut person = Person::come_back(&address, Some("h.old.s"));
        person.wait("the refusal", |app| !app.store.is_live());
        server.join().unwrap();
        assert!(person.app.screen == Screen::Login && person.token().is_none() && person.dialogs() == 0);
    }

    #[test]
    fn a_suspended_user_is_told_and_their_login_forgotten() {
        let (address, server) = answer_with(vec![(403, r#"{"message":"message:account-suspended","data":{"suspendedUntil":-1}}"#)]);
        let mut person = Person::come_back(&address, Some("h.old.s"));
        person.wait("the refusal", |app| !app.store.is_live());
        server.join().unwrap();
        assert!(person.token().is_none() && person.dialogs() == 1);
    }

    #[test]
    fn a_kept_login_stays_when_nobody_answers() {
        let mut person = Person::come_back(&nobody(), Some("h.old.s"));
        person.wait("the failure", |app| !app.store.is_live());
        assert_eq!((person.token().as_deref(), person.dialogs()), (Some("h.old.s"), 1));
    }

    #[test]
    fn a_kept_login_is_only_for_the_service_that_gave_it() {
        let mut person = Person::come_back(&nobody(), Some("h.old.s"));
        person.app.from_file = person.app.remembered.clone();
        person.app.use_service(nobody());
        person.app.log_in_again(&Context::default());
        assert!(!person.app.store.is_live() && person.token().is_none());
    }

    #[test]
    fn signing_in_remembers_what_was_ticked() {
        let (address, server) = answer_with(vec![(200, NEW_TOKEN); 4]);
        let mut person = Person::come_back(&address, None);
        person.app.main_window_mut().set("remember", 1);
        person.app.main_window_mut().set("auto-login", 1);
        person.log_in_as("amy", "secret-1");
        person.wait("the login", |app| app.store.is_live() && !app.own_id().is_empty());
        assert_eq!(person.app.remembered.password("amy", KEYS), "secret-1");
        assert!(person.app.remembered.account("amy").unwrap().is_auto_login && person.app.remembered.last == "amy");
        assert!(person.token().is_some());

        // Signing out ends the login, but the account is filled in again.
        person.app.log_out(&Context::default(), None);
        assert!(person.token().is_none());
        assert_eq!((person.app.inputs.get("login/account"), person.app.inputs.get("login/password")), ("amy", "secret-1"));

        // Who was not to be heard is still not heard the next time.
        person.log_in_as("amy", "secret-1");
        person.wait("the login", |app| app.store.is_live() && !app.own_id().is_empty());
        let loud = person.app.store.live.as_mut().unwrap().ids.number("loud");
        person.app.toggle_user(loud);
        person.app.log_out(&Context::default(), None);
        assert!(person.app.muted.is_empty() && person.app.muted_names == ["loud"]);
        person.log_in_as("amy", "secret-1");
        person.wait("the login", |app| app.store.is_live() && !app.own_id().is_empty());
        let loud = person.app.store.live.as_mut().unwrap().ids.number("loud");
        assert!(person.app.muted.contains(&loud));
        person.app.log_out(&Context::default(), None);

        // Without the tick the entry goes.
        person.app.main_window_mut().set("remember", 0);
        person.log_in_as("amy", "secret-1");
        person.wait("the login", |app| app.store.is_live() && !app.own_id().is_empty());
        assert!(person.app.remembered.accounts.is_empty());
        server.join().unwrap();
    }

    #[test]
    fn a_wrong_password_changes_nothing_that_is_kept() {
        let (address, server) = answer_with(vec![(401, r#"{"message":"message:password-incorrect"}"#)]);
        let mut person = Person::come_back(&address, None);
        person.app.remembered.session = Some((address.to_string(), "h.old.s".into()));
        person.app.main_window_mut().set("remember", 1);
        person.log_in_as("amy", "wrong");
        person.wait("the refusal", |app| app.screen == Screen::Login);
        server.join().unwrap();
        assert!(person.app.remembered.accounts.is_empty() && person.app.inputs.get("login/password") == "wrong");
        assert_eq!(person.token().as_deref(), Some("h.old.s"));
    }

    /// `cargo test closed_and_opened -- --ignored --nocapture`, with accounts in `RICECALL_LOGINS`.
    #[test]
    #[ignore = "needs the test stack"]
    fn the_program_is_closed_and_opened_again() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (account, password) = logins.split(',').next().unwrap().split_once(':').expect("account:password");
        let folder = std::env::temp_dir().join(format!("ricecall-rust-again-{}", std::process::id()));
        crate::storage::TEST_FOLDER.set(Some(folder.clone()));
        let open = || {
            let ctx = Context::default();
            let mut app = App::new(&ctx);
            app.restore(&ctx);
            app.use_service(Address::parse("http://localhost:4500").unwrap());
            app.log_in_again(&ctx);
            Person { app, start: Instant::now() }
        };
        let mut person = open();
        assert!(!person.app.store.is_live());
        person.app.main_window_mut().set("remember", 1);
        person.log_in_as(account, password);
        person.wait("the home page", |app| app.screen == Screen::Home);
        let name = person.app.store.user.name.clone();
        person.app.save();
        drop(person);
        let file = std::fs::read_to_string(folder.join("settings.json")).unwrap();
        assert!(file.contains(account) && !file.contains(password), "the password must not be in the file");

        let mut person = open();
        person.wait("the home page without signing in", |app| app.screen == Screen::Home);
        assert_eq!(person.app.store.user.name, name);
        person.app.log_out(&Context::default(), None);
        assert_eq!(person.app.inputs.get("login/account"), account);
        person.app.save();
        drop(person);

        // Whoever signs out has to sign in again.
        let person = open();
        assert!(!person.app.store.is_live() && person.app.screen == Screen::Login);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[ignore = "needs the test stack"]
    fn two_people() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (mut a, mut b) = (Person::sign_in(one), Person::sign_in(two));
        let (a_name, b_name) = (a.app.store.user.name.clone(), b.app.store.user.name.clone());

        // The voice group: coming in, seeing each other, the events of it.
        a.enter(&group());
        make_channels(&mut a);
        b.enter(&group());
        a.wait("the other one", |app| app.member_named(&b_name).is_some());
        b.wait("the other one", |app| app.member_named(&a_name).is_some());
        a.wait("the event that the other one came", |app| app.store.channel_events.iter().any(|event| event.kind == EventKind::Join));
        let b_id = a.app.member_named(&b_name).unwrap().user.id;
        let a_id = b.app.member_named(&a_name).unwrap().user.id;
        assert!(a.app.store.current_server().permission >= SERVER_OWNER);
        assert!(b.app.store.current_server().permission < SERVER_ADMIN);

        // An earlier run may have stopped while the other one was no member.
        make_member(&mut a, &mut b);

        // Channels
        let chat = b.app.channel_named("聊天");
        b.app.store.enter_channel(chat, None);
        b.wait("being in the channel", |app| app.store.channel == app.channel_named("聊天"));
        a.wait("the other one in the channel", |app| app.member_named(&b_name).unwrap().channel == Some(app.channel_named("聊天")));
        let chat = a.app.channel_named("聊天");
        a.app.store.enter_channel(chat, None);
        a.wait("being in the channel", |app| app.store.channel == app.channel_named("聊天"));

        // Messages
        a.app.store.send_channel_message("<p>你好 <strong>B</strong> &lt;b&gt;</p>");
        b.wait("the message", |app| app.store.messages.iter().any(|message| message.content.contains("你好") && message.sender.as_ref().is_some_and(|sender| sender.name == a_name)));
        a.wait("the own message", |app| app.store.messages.iter().any(|message| message.content.contains("你好")));
        a.app.store.broadcast(None, "廣播測試".into());
        b.wait("the broadcast", |app| app.store.action_message.as_ref().is_some_and(|message| message.content.contains("廣播測試")));

        // What a moderator can do
        a.app.store.set_nickname(a.app.here(), b_id, Some("小B".into()));
        b.wait("the nickname", |app| app.store.member(app.store.user.id).is_some_and(|member| member.nickname.as_deref() == Some("小B")));
        a.app.store.mute(b_id, true, true);
        a.wait("that the other one is muted", |app| app.store.member(b_id).unwrap().is_text_muted);
        a.app.store.mute(b_id, true, false);
        a.wait("that the other one may write", |app| !app.store.member(b_id).unwrap().is_text_muted);
        // A channel on the top level is a category, which has administrators but no moderators.
        a.app.store.set_permission(a.app.here(), b_id, CHANNEL_ADMIN, true, a.app.store.channel);
        b.wait("being an administrator of the channel", |app| app.store.level_in(app.store.channel) == CHANNEL_ADMIN);
        assert_eq!(b.app.store.current_server().permission, MEMBER, "only in this channel");
        a.app.store.set_permission(a.app.here(), b_id, CHANNEL_ADMIN, false, a.app.store.channel);
        b.wait("being a member again", |app| app.store.level_in(app.store.channel) == MEMBER);
        a.app.store.set_nickname(a.app.here(), b_id, None);
        b.wait("no nickname", |app| app.store.member(app.store.user.id).is_some_and(|member| member.nickname.is_none()));

        // The microphone
        a.app.store.toggle_mic();
        b.wait("who speaks", |app| app.store.queue == [a_id]);
        b.app.store.toggle_mic();
        a.wait("both", |app| app.store.queue.len() == 2);
        a.app.store.toggle_mic();
        a.wait("having no microphone", |app| app.store.queue_position().is_none());
        b.wait("having the microphone", |app| app.store.queue_position() == Some(0));
        b.app.store.toggle_mic();
        b.wait("an empty queue", |app| app.store.queue.is_empty());

        // Channels are made, changed, put in order and deleted.
        for channel in a.app.store.channels.iter().filter(|channel| channel.name.starts_with("臨時")).map(|channel| channel.id).collect::<Vec<_>>() {
            a.app.store.delete_channel(channel);
        }
        a.settle();
        b.settle();
        a.app.store.create_channel("臨時".into(), None);
        b.wait("the new channel", |app| app.store.channels.iter().any(|channel| channel.name == "臨時"));
        a.settle();
        let new = a.app.channel_named("臨時");
        a.app.store.change_channel(new, |channel| (channel.name, channel.password, channel.visibility) = ("臨時二".into(), "1234".into(), Visibility::Private));
        b.wait("the new name", |app| app.store.channels.iter().any(|channel| channel.name == "臨時二" && channel.visibility == Visibility::Private));
        let private = b.app.channel_named("臨時二");
        b.app.close_popups();
        b.app.store.enter_channel(private, Some("9999"));
        b.wait("that the password is wrong", |app| app.popups().next().is_some());
        b.app.close_popups();
        b.app.store.enter_channel(private, Some("1234"));
        b.wait("being in the private channel", |app| app.store.channel == private);
        a.settle();
        let mut order: Vec<Id> = a.app.store.channels.iter().map(|channel| channel.id).collect();
        order.retain(|id| *id != new);
        order.insert(1, new);
        a.app.store.order_channels(&order);
        b.wait("the new order", |app| app.store.channels.get(1).is_some_and(|channel| channel.name == "臨時二"));
        a.app.store.delete_channel(new);
        b.wait("being back in the lobby", |app| app.store.current_channel().is_lobby && app.store.channels.iter().all(|channel| channel.name != "臨時二"));

        // Settings of the voice group
        let server = a.app.store.current_server();
        a.app.store.edit_server(Server { slogan: "Rust 測試".into(), ..server.clone() });
        b.wait("the slogan", |app| app.store.current_server().slogan == "Rust 測試");
        a.settle();
        a.app.store.edit_server(Server { slogan: server.slogan.clone(), ..a.app.store.current_server() });
        b.wait("the old slogan", |app| app.store.current_server().slogan == server.slogan);
        a.app.open(Popup::ServerSetting(server.id));
        a.wait("all members", |app| app.store.server_roster.len() >= 2);
        a.app.open(Popup::ChannelSetting(chat));
        a.wait("the members of the channel", |app| app.store.members_of_channel(chat).len() >= 2);
        a.app.close_popups();

        // Out of the channel, out of the voice group, and back
        a.app.store.move_member(b_id, chat);
        b.wait("being moved", |app| app.store.channel == app.channel_named("聊天"));
        a.settle();
        a.app.store.remove_from_channel(b_id, time::now() + 60);
        b.wait("being in the lobby", |app| app.store.current_channel().is_lobby);
        a.app.store.unblock(a.app.here(), b_id, Some(chat));
        a.app.store.remove_member(a.app.here(), b_id, time::now() + 60);
        b.wait("being out", |app| app.store.server.is_none() && app.screen == Screen::Home);
        a.wait("that the other one is out", |app| app.member_named(&b_name).is_none());
        a.app.store.unblock(a.app.here(), b_id, None);
        a.settle();
        b.settle();
        b.app.close_popups();
        // Being thrown out ends the membership, so the way back in is an invitation.
        b.enter(&group());
        a.wait("the other one again", |app| app.member_named(&b_name).is_some());
        make_member(&mut a, &mut b);

        // Friends
        a.settle();
        if a.app.store.is_friend(b_id) {
            a.app.store.delete_friend(b_id);
        }
        let old: Vec<Id> = a.app.store.friend_groups.iter().filter(|group| group.name == "測試分組").map(|group| group.id).collect();
        old.into_iter().for_each(|id| a.app.store.delete_friend_group(id));
        a.settle();
        b.wait("no friend", |app| !app.store.is_friend(a_id));
        b.app.search_user_for_test(&a.app.store.user.display_id);
        b.wait("the application form", |app| app.popups().any(|(_, popup)| matches!(popup, Popup::ApplyFriend(_))));
        b.app.store.apply_friend(a_id, "交個朋友", None);
        a.wait("the friend application", |app| app.store.friend_applications.iter().any(|application| application.description == "交個朋友"));
        a.app.store.create_friend_group("測試分組".into());
        a.wait("the friend group", |app| app.store.friend_groups.iter().any(|group| group.name == "測試分組"));
        let group = a.app.store.friend_groups.iter().find(|group| group.name == "測試分組").unwrap().id;
        a.app.store.approve_friend(b_id, Some(group), "備註".into());
        a.wait("the friend", |app| app.store.friend(b_id).is_some_and(|friend| friend.relation == Relation::Friend && friend.note == "備註" && friend.group == Some(group)));
        b.wait("the friend", |app| app.store.is_friend(a_id));
        a.wait("where the friend is", |app| app.store.friend(b_id).unwrap().server == app.store.server);
        b.app.store.set_status(Status::Dnd);
        a.wait("the friend's status", |app| app.store.friend(b_id).unwrap().user.status == Status::Dnd);
        b.app.store.set_status(Status::Online);
        b.app.store.edit_user(User { signature: format!("簽名 {}", time::now()), ..b.app.store.user.clone() });
        a.wait("what the friend did", |app| app.store.activities.first().is_some_and(|activity| activity.content.starts_with("簽名")));

        // Conversations
        a.app.close_popups();
        b.app.close_popups();
        a.app.store.send_direct_message(b_id, "<p>私訊一</p>");
        b.wait("the window of the conversation", |app| app.popups().any(|(_, popup)| *popup == Popup::DirectMessage(a_id)));
        b.wait("the message in it", |app| app.store.direct_messages.iter().any(|(with, message)| *with == a_id && message.content.contains("私訊一")));
        b.app.store.shake(a_id);
        let nudge = i18n::t("message:receive-shake-window");
        a.wait("the nudge", |app| app.store.direct_messages.iter().any(|(with, message)| *with == b_id && message.content == nudge));
        a.app.close_popups();
        a.app.open(Popup::ChatHistory(b_id));
        a.wait("old messages", |app| app.store.history.as_ref().is_some_and(|history| history.total > 0 && history.messages.iter().any(|message| message.content.contains("私訊一"))));
        a.app.open(Popup::UserInfo(b_id));
        a.wait("the friend's voice groups", |app| app.store.shared.contains_key(&b_id));

        // Pictures go to the service and come back from it.
        let picture = |color: [u8; 4]| assets::add(image::RgbaImage::from_pixel(64, 64, image::Rgba(color)));
        a.app.store.edit_user(User { avatar: picture([200, 80, 40, 255]), ..a.app.store.user.clone() });
        a.wait("the own picture", |app| app.store.user.avatar.starts_with("http://localhost"));
        b.wait("the friend's picture", |app| app.store.friend(a_id).unwrap().user.avatar.starts_with("http://localhost"));
        let address = b.app.store.friend(a_id).unwrap().user.avatar.clone();
        b.wait("its bytes", |_| assets::web_size(&address) == Some(eframe::egui::vec2(64.0, 64.0)));
        a.app.store.edit_server(Server { avatar: picture([40, 120, 200, 255]), ..a.app.store.current_server() });
        a.wait("the picture of the own voice group", |app| app.store.current_server().avatar.starts_with("http://localhost"));
        b.wait("the picture of the voice group", |app| app.store.current_server().avatar.starts_with("http://localhost"));

        // A picture in a message.
        let blue = image::RgbaImage::from_pixel(300, 200, image::Rgba([20, 60, 220, 255]));
        a.app.send_picture("test", "blue.png".to_owned(), assets::png(&blue));
        a.wait("the picture in the editor", |app| !app.inputs.get("test").is_empty());
        let html = rich::to_html(&a.app.inputs.rich("test"));
        assert!(html.starts_with("<img src=\"http://localhost:4500/"), "{html}");
        a.app.store.send_direct_message(b_id, &html);
        b.wait("the message with the picture", |app| app.store.direct_messages.iter().any(|(_, message)| message.content.contains("<img")));

        // Clean up
        a.app.store.delete_friend_group(group);
        a.wait("no friend group", |app| app.store.friend_groups.iter().all(|other| other.id != group));
        a.app.store.delete_friend(b_id);
        b.wait("no friend", |app| !app.store.is_friend(a_id));
        b.app.store.leave_server();
        b.wait("the home page", |app| app.store.server.is_none() && app.screen == Screen::Home);
        a.wait("the event that the other one left", |app| app.store.channel_events.first().is_some_and(|event| event.kind == EventKind::Leave));
    }

    /// What `two_people` leaves out.
    #[test]
    #[ignore = "needs the test stack"]
    fn rarer_actions() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let proxy = Middleman::start();
        let (mut a, mut b) = (Person::sign_in(one), Person::sign_in_at(two, &proxy.address()));
        let b_name = b.app.store.user.name.clone();
        a.enter(&group());
        make_channels(&mut a);
        b.enter(&group());
        a.wait("the other one", |app| app.member_named(&b_name).is_some());
        let b_id = a.app.member_named(&b_name).unwrap().user.id;
        let (a_own, b_own, server) = (a.app.store.user.id, b.app.store.user.id, b.app.store.server.unwrap());
        make_member(&mut a, &mut b);

        // The connection breaks and comes back.
        proxy.cut(true);
        b.wait("that the connection is lost", |app| app.offline_since.is_some());
        proxy.cut(false);
        b.wait("the connection", |app| app.offline_since.is_none());
        b.wait("being in the voice group again", |app| app.store.server.is_some() && app.member_named(&b_name).is_some());
        // The service lets the user in again a moment after the connection is there.
        for _ in 0..5 {
            b.settle();
        }
        a.app.store.broadcast(None, "還在嗎".into());
        b.wait("a message after that", |app| app.store.action_message.as_ref().is_some_and(|message| message.content.contains("還在嗎")));

        // Searching by name, favourites
        b.app.inputs.set("home/search", "QA測試群2");
        b.app.search_at = None;
        b.app.search_servers(false);
        b.wait("what was found", |app| app.store.servers.iter().filter(|server| server.name.starts_with("QA測試群2")).count() > 1);
        let was = b.app.store.current_server().is_favorite;
        for wanted in [!was, was] {
            b.app.store.toggle_favorite(server);
            b.wait("the favourite", |app| app.store.current_server().is_favorite == wanted);
        }

        // No member any more, then asking to become one
        b.app.store.terminate(b_own, server);
        b.wait("being a guest", |app| app.store.current_server().permission < MEMBER);
        b.app.store.apply_member(server, "請讓我加入");
        a.app.open(Popup::ServerSetting(a.app.store.server.unwrap()));
        a.wait("the application", |app| app.store.member_applications.iter().any(|application| application.sender.id == b_id && application.description == "請讓我加入"));
        a.app.store.answer_member(a.app.here(), b_id, true);
        b.wait("being a member", |app| app.store.current_server().permission == MEMBER);
        a.wait("no application", |app| app.store.member_applications.iter().all(|application| application.sender.id != b_id));
        a.app.close_popups();
        b.app.close_popups();

        // Blocking a user
        for is_blocked in [true, false] {
            a.app.store.block_user(b_id, is_blocked);
            a.wait("the block list", |app| app.store.friend(b_id).is_some_and(|friend| friend.is_blocked) == is_blocked);
        }

        // The microphone in a channel with a queue
        for person in [&mut a, &mut b] {
            let queue = person.app.channel_named("排麥");
            person.app.store.enter_channel(queue, None);
            person.wait("the channel with the queue", |app| app.store.channel == queue);
        }
        a.settle();
        a.app.store.clear_queue();
        a.app.store.toggle_mic();
        a.wait("the time", |app| app.store.queue_position() == Some(0) && app.store.queue_left.is_some_and(|left| left > 0));
        let left = a.app.store.queue_left.unwrap();
        a.app.store.add_queue_time(a_own);
        a.wait("more time", |app| app.store.queue_left.is_some_and(|now| now > left + 3));
        b.app.store.toggle_mic();
        b.wait("being second", |app| app.store.queue_position() == Some(1));
        a.app.store.control_queue();
        b.wait("that the queue is controlled", |app| app.store.is_queue_controlled);
        a.settle();
        a.app.store.control_queue();
        b.wait("that the queue runs", |app| !app.store.is_queue_controlled);
        a.app.store.toggle_mic();
        b.wait("being first", |app| app.store.queue_position() == Some(0));
        a.settle();
        a.app.store.take_mic_directly();
        a.wait("speaking beside", |app| app.store.queue_direct == 1);
        b.wait("who speaks beside", |app| app.store.queue_direct == 1 && app.store.queue_position() == Some(0));
        a.app.store.toggle_mic();
        a.wait("having no microphone", |app| app.store.queue_direct == 0);
        a.app.store.remove_from_queue(b_id);
        b.wait("being out of the queue", |app| app.store.queue.is_empty());
        a.app.store.add_to_queue(b_id, a.app.store.channel);
        b.wait("being put into the queue", |app| app.store.queue_position() == Some(0));
        b.app.store.toggle_mic();
        b.wait("an empty queue", |app| app.store.queue.is_empty());

        // A new voice group; one is enough for all runs.
        let is_mine = |server: &Server| server.name == "Rust 測試群";
        if !b.app.store.servers.iter().any(is_mine) {
            b.app.store.create_server("Rust 測試群".into(), "由測試建立".into(), crate::data::ServerKind::Game, String::new());
        }
        b.wait("the own voice group", |app| app.store.servers.iter().any(is_mine));

        // The same account signs in elsewhere.
        let other = Person::sign_in(two);
        b.wait("being signed out", |app| app.screen == Screen::Login && app.popups().any(|(_, popup)| popup.dialog_text().is_some()));
        drop(other);
    }

    /// The order of the queue, two voices at once, and applications that are refused. `RICECALL_LOGINS` has three accounts.
    #[test]
    #[ignore = "needs the test stack"]
    fn three_people() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let mut people: Vec<Person> = logins.split(',').map(Person::sign_in).collect();
        let [a, b, c] = people.as_mut_slice() else { panic!("three accounts") };
        for person in [&mut *a, &mut *b, &mut *c] {
            person.enter(&group());
        }
        make_channels(a);
        let (b_name, c_name) = (b.app.store.user.name.clone(), c.app.store.user.name.clone());
        a.wait("the others", |app| [&b_name, &c_name].iter().all(|name| app.member_named(name).is_some()));
        let [b_id, c_id] = [&b_name, &c_name].map(|name| a.app.member_named(name).unwrap().user.id);

        // An application to become a member
        let server = c.app.store.server.unwrap();
        if c.app.store.current_server().permission >= MEMBER {
            c.app.store.terminate(c.app.store.user.id, server);
            c.wait("being a guest", |app| app.store.current_server().permission < MEMBER);
        }
        c.app.store.apply_member(server, "不會被接受");
        a.app.open(Popup::ServerSetting(a.app.store.server.unwrap()));
        a.wait("the application", |app| app.store.member_applications.iter().any(|application| application.sender.id == c_id));
        a.app.store.answer_member(a.app.here(), c_id, false);
        a.wait("no application", |app| app.store.member_applications.iter().all(|application| application.sender.id != c_id));
        c.settle();
        assert!(c.app.store.current_server().permission < MEMBER);
        a.app.close_popups();
        make_member(a, c);

        let go = |person: &mut Person, name: &str| {
            let channel = person.app.channel_named(name);
            person.app.store.enter_channel(channel, None);
            person.wait("the channel", |app| app.store.channel == channel);
        };
        for person in [&mut *a, &mut *b, &mut *c] {
            go(person, "排麥");
        }
        a.settle();
        a.app.store.clear_queue();
        a.settle();
        for (place, person) in [&mut *a, &mut *b, &mut *c].into_iter().enumerate() {
            person.app.store.toggle_mic();
            person.wait("the place in the queue", |app| app.store.queue_position() == Some(place));
        }
        a.wait("the whole queue", |app| app.store.queue.len() == 3);
        for (from, to) in [(2, 1), (1, 2)] {
            a.app.store.move_in_queue(c_id, from, to);
            c.wait("the new place", |app| app.store.queue_position() == Some(to));
            b.wait("the new place of the other", |app| app.store.queue_position() == Some(from));
        }
        a.app.store.clear_queue();
        c.wait("an empty queue", |app| app.store.queue.is_empty());

        // Two speak at the same time.
        let (says, also_says, _hears) = (b.talk(&[]), c.talk(&[]), a.talk(&[]));
        for person in [&mut *a, &mut *b, &mut *c] {
            go(person, "聊天");
        }
        for person in [&mut *b, &mut *c] {
            person.app.store.toggle_mic();
            person.wait("the microphone", |app| app.store.has_microphone() && app.voice.round_trip() > 0);
        }
        a.wait("the connection for hearing", |app| app.voice.round_trip() > 0);
        *says.says.lock().unwrap() = devices::melody(4.0);
        *also_says.says.lock().unwrap() = devices::melody(2.0);
        a.wait("both voices", |app| app.is_talking(b_id) && app.is_talking(c_id));
        a.wait("only one voice", |app| app.is_talking(b_id) && !app.is_talking(c_id));
        a.wait("silence", |app| !app.is_talking(b_id));

        // An application to become a friend
        let a_id = c.app.member_named(&a.app.store.user.name).unwrap().user.id;
        assert!(c.app.store.friend(a_id).is_none(), "they are friends already");
        c.app.store.apply_friend(a_id, "不會被接受", None);
        a.wait("the application of a friend", |app| app.store.friend_applications.iter().any(|application| application.sender.id == c_id));
        a.app.store.reject_friends(&[c_id]);
        a.wait("no application of a friend", |app| app.store.friend_applications.is_empty());
        c.settle();
        assert!(c.app.store.friend(a_id).is_none_or(|friend| friend.relation != crate::data::Relation::Friend));
    }

    /// Two accounts of the test stack that are not like others: a name with HTML and a suspended one.
    #[test]
    #[ignore = "needs the test stack"]
    fn strange_accounts() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (named, suspended) = logins.split_once(',').expect("two accounts");
        let named = Person::sign_in(named);
        println!("name: {}", named.app.store.user.name);
        assert!(named.app.store.user.name.contains('<'));
        let mut suspended = Person::try_to_sign_in(suspended, "http://localhost:4500");
        suspended.wait("the reason", |app| app.screen == Screen::Login && app.popups().any(|(_, popup)| popup.dialog_text().is_some()));
        suspended.app.popups().for_each(|(_, popup)| println!("text: {:?}", popup.dialog_text()));
        let (account, _) = logins.split_once(':').unwrap();
        let mut wrong = Person::try_to_sign_in(&format!("{account}x:none"), "http://localhost:4500");
        wrong.wait("the error", |app| app.screen == Screen::Login && app.popups().any(|(_, popup)| popup.dialog_text().is_some()));
        wrong.app.popups().for_each(|(_, popup)| println!("text: {:?}", popup.dialog_text()));
    }

    #[test]
    #[ignore = "makes an account in the test stack"]
    fn a_new_account() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.use_service(Address::parse("http://localhost:4500").unwrap());
        let number = time::now() % 100_000_000;
        for (field, text) in [("account", format!("rust{number}")), ("password", format!("Test{number}")), ("name", "Rust新人".into()), ("email", format!("rust{number}@example.com"))] {
            app.inputs.set(format!("register/{field}"), text);
        }
        app.screen = Screen::Register;
        app.register(&ctx);
        let mut person = Person { app, start: Instant::now() };
        person.wait("the answer", |app| app.popups().next().is_some());
        person.app.popups().for_each(|(_, popup)| println!("text: {:?}", popup.dialog_text()));
        assert!(person.app.screen == Screen::Register && person.says("example.com"), "the login page waits until the user has read it");
    }

    /// Finds the melody in what was heard: where it starts, how alike it is and how many notes are the same.
    fn compare(said: &[Frame], heard: &[Frame]) -> (usize, f64, usize) {
        let alike = |start: usize, step: usize| {
            let (mut both, mut a, mut b) = (0.0, 0.0, 0.0);
            for (said, heard) in said.iter().zip(&heard[start..]).step_by(step) {
                for side in 0..2 {
                    let (said, heard) = (f64::from(said[side]), f64::from(heard[side]));
                    (both, a, b) = (both + said * heard, a + said * said, b + heard * heard);
                }
            }
            both / (a * b).sqrt().max(1e-9)
        };
        let best = |places: std::ops::Range<usize>, by: usize, step: usize| places.step_by(by).max_by(|a, b| alike(*a, step).total_cmp(&alike(*b, step))).unwrap();
        if heard.len() <= said.len() {
            return (0, 0.0, 0);
        }
        let rough = best(0..heard.len() - said.len(), 12, 60);
        let start = best(rough.saturating_sub(24)..(rough + 24).min(heard.len() - said.len()), 1, 4);
        // The height of a tone is how often it rises through zero.
        let length = 12_000;
        let height = |frames: &[Frame], side: usize| frames.windows(2).filter(|pair| pair[0][side] <= 0.0 && pair[1][side] > 0.0).count();
        let places = (0..said.len() / length).flat_map(|note| [0, 1].map(|side| (note * length + 1200, side)));
        let same = places.filter(|(place, side)| height(&said[*place..place + 9600], *side).abs_diff(height(&heard[start + place..start + place + 9600], *side)) <= 1).count();
        (start, alike(start, 1), same)
    }

    /// How many notes of the melody, two for each quarter of a second, were heard near their time. A connection plays some moments slower or faster,
    /// above all when it is new, so every note is looked for by itself, up to a quarter of a second beside its time after the first sound.
    fn notes_heard(said: &[Frame], heard: &[Frame]) -> usize {
        const NOTE: usize = 12_000;
        const PART: usize = 4_800;
        let begin = |frames: &[Frame]| frames.iter().position(|frame| frame.iter().any(|side| side.abs() > 0.05));
        let (Some(first), Some(own)) = (begin(heard), begin(said)) else { return 0 };
        let is_heard = |note: usize, side: usize| {
            let from = note * NOTE + (NOTE - PART) / 2;
            let part: Vec<f32> = said[from..from + PART].iter().step_by(8).map(|frame| frame[side]).collect();
            let place = (first + from).saturating_sub(own);
            (place.saturating_sub(NOTE)..place + NOTE).step_by(8).take_while(|at| at + PART <= heard.len()).any(|at| {
                let (mut both, mut a, mut b) = (0.0, 0.0, 0.0);
                for (said, heard) in part.iter().zip(heard[at..].iter().step_by(8)) {
                    (both, a, b) = (both + said * heard[side], a + said * said, b + heard[side] * heard[side]);
                }
                both / (a * b).sqrt().max(1e-6) > 0.8
            })
        };
        (0..said.len() / NOTE).flat_map(|note| [0, 1].map(|side| is_heard(note, side))).filter(|is_heard| *is_heard).count()
    }

    #[test]
    fn notes_are_heard_when_they_are_there() {
        let melody = devices::melody(2.0);
        let quiet = vec![[0.0; 2]; 24_000];
        let around = |sound: &[Frame]| [&quiet, sound, &quiet].concat();
        assert_eq!(notes_heard(&melody, &around(&melody)), 16);
        // Some moments are left out and others are played twice.
        let uneven = [&melody[..20_000], &melody[21_500..50_000], &melody[48_000..70_000], &melody[72_000..]].concat();
        assert!(notes_heard(&melody, &around(&uneven)) >= 15);
        // Silence, only one side, the second half missing, and other notes are something else.
        assert_eq!(notes_heard(&melody, &around(&vec![[0.0; 2]; melody.len()])), 0);
        let left: Vec<Frame> = melody.iter().map(|frame| [frame[0], 0.0]).collect();
        assert_eq!(notes_heard(&melody, &around(&left)), 8);
        let half = [&melody[..48_000], &vec![[0.0; 2]; 48_000]].concat();
        assert!((7..=9).contains(&notes_heard(&melody, &around(&half))));
        let swapped: Vec<Frame> = melody.iter().map(|frame| [frame[1], frame[0]]).collect();
        assert!(notes_heard(&melody, &around(&swapped)) <= 8, "{}", notes_heard(&melody, &around(&swapped)));
    }

    /// `cargo test a_voice_reaches -- --ignored --nocapture`, with two accounts in `RICECALL_LOGINS`.
    #[test]
    #[ignore = "needs the test stack"]
    fn a_voice_reaches_the_others() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (mut a, mut b) = (Person::sign_in(one), Person::sign_in(two));
        let (says, hears) = (a.talk(&[]), b.talk(&[]));
        a.enter(&group());
        make_channels(&mut a);
        b.enter(&group());
        let place = a.app.store.current_channel().name;
        if b.app.store.current_channel().name != place {
            let id = b.app.store.channels.iter().find(|channel| channel.name == place).unwrap().id;
            b.app.store.enter_channel(id, None);
            b.wait("being in the same channel", |app| app.store.channel == id);
        }
        let name = a.app.store.user.name.clone();
        b.wait("seeing the other", |app| app.member_named(&name).is_some());
        let speaker = b.app.member_named(&name).unwrap().user.id;
        assert!(!b.app.is_talking(speaker));

        // The microphone brings the connection, and the voice shows on both sides.
        a.app.store.toggle_mic();
        a.wait("the microphone", |app| app.store.has_microphone());
        a.wait("the connection for speaking", |app| app.voice.round_trip() > 0);
        b.wait("the connection for hearing", |app| app.voice.round_trip() > 0);
        let folder = std::env::temp_dir().join(format!("ricecall-rust-recording-{}", std::process::id()));
        b.app.settings.set_text("recordSavePath", &folder.to_string_lossy());
        b.app.toggle_recording();
        assert!(b.app.recording_since.is_some());
        let melody = devices::melody(4.0);
        *says.says.lock().unwrap() = melody.clone();
        a.wait("the own voice", |app| app.voice.is_talking() && app.voice.step() > 0);
        b.wait("the voice of the other", |app| app.is_talking(speaker));
        b.wait("silence again", |app| !app.is_talking(speaker));
        let heard = std::mem::take(&mut *hears.heard.as_ref().unwrap().lock().unwrap());
        let (start, alike, same) = compare(&melody, &heard);
        println!("heard {:.1} s; the melody starts after {} ms, {:.1} % alike, {same} of 32 notes", heard.len() as f32 / 48_000.0, start / 48, alike * 100.0);
        assert!(same >= 30, "{same} of 32 notes");
        b.app.toggle_recording();
        let file = std::fs::read_dir(&folder).unwrap().next().unwrap().unwrap().path();
        // The rest is written a moment later.
        thread::sleep(Duration::from_millis(300));
        let recorded = recorder::read(&std::fs::read(&file).unwrap());
        let (_, alike, same) = compare(&melody, &recorded);
        println!("recorded {:.1} s in {:?}, {:.1} % alike, {same} of 32 notes", recorded.len() as f32 / 48_000.0, file.file_name().unwrap(), alike * 100.0);
        assert!(same >= 30, "{same} of 32 notes");
        std::fs::remove_dir_all(folder).unwrap();

        // Who is muted here is not heard, and neither is who has given back the microphone.
        b.app.muted.insert(speaker);
        *says.says.lock().unwrap() = devices::melody(1.0);
        a.wait("speaking again", |app| app.voice.is_talking());
        for _ in 0..5 {
            b.settle();
            assert!(!b.app.is_talking(speaker));
        }
        b.app.muted.clear();
        a.app.store.toggle_mic();
        a.wait("being without the microphone", |app| !app.store.has_microphone() && !app.voice.is_talking());
        let quiet = |sound: &Pretend| sound.heard.as_ref().unwrap().lock().unwrap().len();
        b.settle();
        b.wait("the speaker at rest", |_| {
            let before = quiet(&hears);
            thread::sleep(Duration::from_millis(50));
            quiet(&hears) == before
        });
        // In another channel it goes on.
        for person in [&mut a, &mut b] {
            let id = person.app.store.channels.iter().find(|channel| channel.name == "聊天").unwrap().id;
            person.app.store.enter_channel(id, None);
            person.wait("the other channel", |app| app.store.channel == id);
        }
        a.app.store.toggle_mic();
        a.wait("the microphone in the other channel", |app| app.store.has_microphone());
        // The voice goes on while the user looks at another page.
        a.app.screen = Screen::Home;
        *says.says.lock().unwrap() = devices::melody(3.0);
        b.wait("the voice in the other channel", |app| app.is_talking(speaker));

        a.app.store.leave_server();
        a.wait("being out", |app| app.store.server.is_none());
        a.wait("no connection", |app| app.voice.round_trip() == 0);
        b.wait("silence without the other", |app| !app.is_talking(speaker));
        b.app.store.leave_server();
        b.wait("being out", |app| app.store.server.is_none());
    }

    /// `cargo test mixed_in -- --ignored --nocapture`, with two accounts in `RICECALL_LOGINS`.
    #[test]
    #[ignore = "needs the test stack"]
    fn what_is_mixed_in_reaches_the_others() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (mut a, mut b) = (Person::sign_in(one), Person::sign_in(two));
        let (sound, hears) = (a.talk(&[]), b.talk(&[]));
        for person in [&mut a, &mut b] {
            person.enter(&group());
            let channel = person.app.channel_named("聊天");
            person.app.store.enter_channel(channel, None);
            person.wait("the channel", |app| app.store.channel == channel);
        }
        a.app.store.toggle_mic();
        a.wait("the connection for speaking", |app| app.voice.round_trip() > 0);
        b.wait("the connection for hearing", |app| app.voice.round_trip() > 0);
        // The key for speaking is not pressed, so only the mixed sound is on the way.
        a.app.settings.set("isVoiceActivated", 0);
        a.app.toggle_mixing();
        a.settle();
        let melody = devices::melody(4.0);
        *sound.plays.lock().unwrap() = melody.clone();
        a.wait("the mixed sound", |app| app.voice.is_talking());
        a.wait("its end", |app| !app.voice.is_talking());
        a.settle();
        let heard = std::mem::take(&mut *hears.heard.as_ref().unwrap().lock().unwrap());
        let (_, alike, same) = compare(&melody, &heard);
        println!("melody: {:.1} % alike, {same} of 32 notes", alike * 100.0);
        assert!(same >= 30, "{same} of 32 notes");
        a.app.toggle_mixing();
        a.app.store.toggle_mic();
        a.wait("being without the microphone", |app| !app.store.has_microphone());
    }

    /// `cargo test a_lost_voice -- --ignored --nocapture`, with two accounts in `RICECALL_LOGINS`.
    #[test]
    #[ignore = "needs the test stack"]
    fn a_lost_voice_comes_back() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (middle, detour) = (Middleman::start(), Detour::start());
        let (mut a, mut b) = (Person::sign_in_at(one, &middle.address()), Person::sign_in_at(two, &middle.address()));
        let (says, hears) = (a.talk(&[]), b.talk(&[]));
        for person in [&mut a, &mut b] {
            person.enter(&group());
            let channel = person.app.channel_named("聊天");
            person.app.store.enter_channel(channel, None);
            person.wait("the channel", |app| app.store.channel == channel);
        }
        let name = a.app.store.user.name.clone();
        b.wait("seeing the other", |app| app.member_named(&name).is_some());
        let speaker = b.app.member_named(&name).unwrap().user.id;
        a.app.store.toggle_mic();

        let reaches = |a: &mut Person, b: &mut Person, when: &str| {
            a.wait_long("the connection for speaking", 20, |app| app.voice.round_trip() > 0);
            b.wait_long("the connection for hearing", 20, |app| app.voice.round_trip() > 0);
            hears.heard.as_ref().unwrap().lock().unwrap().clear();
            let melody = devices::melody(2.0);
            *says.says.lock().unwrap() = melody.clone();
            b.wait("the voice", |app| app.is_talking(speaker));
            b.wait("silence", |app| !app.is_talking(speaker));
            let heard = std::mem::take(&mut *hears.heard.as_ref().unwrap().lock().unwrap());
            let (_, alike, same) = compare(&melody, &heard);
            println!("{when}: {same} of 16 notes, {:.1} % alike", alike * 100.0);
            assert!(same >= 14, "{when}: {same} of 16 notes");
        };
        reaches(&mut a, &mut b, "before");

        // Only the voice is lost, and comes back by itself.
        detour.cut(true);
        for person in [&mut a, &mut b] {
            person.wait_long("that the voice is lost", 20, |app| app.voice.round_trip() == 0);
            assert!(person.app.offline_since.is_none());
        }
        detour.cut(false);
        reaches(&mut a, &mut b, "after the voice was lost");

        // Everything is lost for longer than the App waits before it says so, but not as long as the service waits.
        detour.cut(true);
        middle.cut(true);
        a.wait("that the connection is lost", |app| app.offline_since.is_some());
        a.wait_long("saying so", 40, App::is_offline);
        detour.cut(false);
        middle.cut(false);
        for person in [&mut a, &mut b] {
            person.wait_long("the connection", 20, |app| app.offline_since.is_none());
            person.wait("the voice group", |app| app.store.server.is_some() && app.member_named(&name).is_some());
        }
        println!("has the microphone: {}", a.app.store.has_microphone());
        reaches(&mut a, &mut b, "after everything was lost");
    }

    /// `cargo test both_voices -- --ignored --nocapture`, with two accounts in `RICECALL_LOGINS`: everything is lost for a while, and both hear each
    /// other again, also when one of them has put the microphone down. After a minute the service takes them out of the voice group; then they are on
    /// the home page, like in the App, and hear each other when they have entered again.
    #[test]
    #[ignore = "needs the test stack"]
    fn both_voices_come_back() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (middle, detour) = (Middleman::start(), Detour::start());
        let mut a = Person::sign_in_at(one, &middle.address());
        let mut b = Person::sign_in_at(two, &middle.address());
        let sounds = [a.talk(&[]), b.talk(&[])];
        let names = [&a, &b].map(|person| person.app.store.user.name.clone());

        let enter_and_speak = |a: &mut Person, b: &mut Person| {
            a.enter(&group());
            make_channels(a);
            b.enter(&group());
            for person in [&mut *a, &mut *b] {
                let channel = person.app.channel_named("聊天");
                person.app.store.enter_channel(channel, None);
                person.wait("the channel", |app| app.store.channel == channel);
            }
            for person in [a, b] {
                person.wait("both people", |app| names.iter().all(|name| app.member_named(name).is_some()));
                person.app.store.toggle_mic();
                person.wait("the microphone", |app| app.store.has_microphone());
            }
        };
        // The first one speaks and the second one hears it, or the other way round.
        let reaches = |a: &mut Person, b: &mut Person, from: usize, when: &str| {
            let (speaker, hearer) = if from == 0 { (a, b) } else { (b, a) };
            let id = hearer.app.member_named(&names[from]).unwrap().user.id;
            // Speaks until somebody hears it: that is how long the way back takes.
            let start = Instant::now();
            while !hearer.app.is_talking(id) {
                assert!(start.elapsed() < Duration::from_secs(10), "{when}: {} is not heard", names[from]);
                *sounds[from].says.lock().unwrap() = devices::melody(0.25);
                speaker.turn();
                hearer.turn();
                thread::sleep(Duration::from_millis(5));
            }
            println!("{when}, {} is heard after {} ms of speaking", names[from], start.elapsed().as_millis());
            let speaker = id;
            sounds[from].says.lock().unwrap().clear();
            hearer.wait("silence before", |app| !app.is_talking(speaker));
            sounds[1 - from].heard.as_ref().unwrap().lock().unwrap().clear();
            let melody = devices::melody(2.0);
            *sounds[from].says.lock().unwrap() = melody.clone();
            hearer.wait_long("the voice", 20, |app| app.is_talking(speaker));
            hearer.wait("silence", |app| !app.is_talking(speaker));
            let heard = std::mem::take(&mut *sounds[1 - from].heard.as_ref().unwrap().lock().unwrap());
            let (same, alike) = (notes_heard(&melody, &heard), compare(&melody, &heard).1);
            println!("{when}, {} is heard: {same} of 16 notes, {:.1} % alike", names[from], alike * 100.0);
            assert!(same >= 14, "{when}: {same} of 16 notes");
        };
        let lose_everything = |a: &mut Person, b: &mut Person, seconds: u64| {
            detour.cut(true);
            middle.cut(true);
            let pass = |a: &mut Person, b: &mut Person, seconds: u64| {
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(seconds) {
                    a.turn();
                    b.turn();
                    thread::sleep(Duration::from_millis(5));
                }
            };
            pass(a, b, seconds);
            assert!(a.app.offline_since.is_some() && b.app.offline_since.is_some(), "nothing was lost");
            detour.cut(false);
            middle.cut(false);
            for person in [&mut *a, &mut *b] {
                person.wait_long("the connection", 30, |app| app.offline_since.is_none());
            }
            // What the service has to say about the time without a connection
            pass(a, b, 1);
        };
        enter_and_speak(&mut a, &mut b);
        reaches(&mut a, &mut b, 0, "before");
        reaches(&mut a, &mut b, 1, "before");
        for seconds in [5, 45] {
            lose_everything(&mut a, &mut b, seconds);
            for person in [&a, &b] {
                assert!(person.app.store.server.is_some() && person.app.store.has_microphone(), "{} lost the place", person.app.store.user.name);
            }
            let when = format!("after {seconds} s without a connection");
            reaches(&mut a, &mut b, 0, &when);
            reaches(&mut a, &mut b, 1, &when);
        }

        a.app.store.toggle_mic();
        a.wait("being without the microphone", |app| !app.store.has_microphone());
        for seconds in [5, 45] {
            lose_everything(&mut a, &mut b, seconds);
            assert!(!a.app.store.has_microphone() && b.app.store.has_microphone());
            reaches(&mut a, &mut b, 1, &format!("without a microphone, after {seconds} s without a connection"));
        }

        lose_everything(&mut a, &mut b, 65);
        for person in [&mut a, &mut b] {
            person.wait("the home page without a voice", |app| app.store.server.is_none() && app.screen == Screen::Home && app.voice.round_trip() == 0);
        }
        enter_and_speak(&mut a, &mut b);
        reaches(&mut a, &mut b, 0, "in the voice group again after 65 s");
        reaches(&mut a, &mut b, 1, "in the voice group again after 65 s");
    }

    /// `cargo test speak_in_turns -- --ignored --nocapture`, with two accounts in `RICECALL_LOGINS`: whoever comes back to the microphone is heard again,
    /// also when nobody else speaks.
    #[test]
    #[ignore = "needs the test stack"]
    fn people_speak_in_turns() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (mut a, mut b) = (Person::sign_in(one), Person::sign_in(two));
        let (_hears, says) = (a.talk(&[]), b.talk(&[]));
        a.enter(&group());
        make_channels(&mut a);
        b.enter(&group());
        for person in [&mut a, &mut b] {
            let channel = person.app.channel_named("聊天");
            person.app.store.enter_channel(channel, None);
            person.wait("the channel", |app| app.store.channel == channel);
        }
        let name = b.app.store.user.name.clone();
        a.wait("the other one", |app| app.member_named(&name).is_some());
        let id = a.app.member_named(&name).unwrap().user.id;
        for turn in 1..=4 {
            b.app.store.toggle_mic();
            b.wait("the microphone", |app| app.store.has_microphone());
            let start = Instant::now();
            while !a.app.is_talking(id) {
                assert!(start.elapsed() < Duration::from_secs(10), "turn {turn}: nothing is heard");
                *says.says.lock().unwrap() = devices::melody(0.25);
                a.turn();
                b.turn();
                thread::sleep(Duration::from_millis(5));
            }
            println!("turn {turn}: heard after {} ms", start.elapsed().as_millis());
            says.says.lock().unwrap().clear();
            b.app.store.toggle_mic();
            b.wait("being without the microphone", |app| !app.store.has_microphone());
            a.wait("silence", |app| !app.is_talking(id));
            a.settle();
        }
    }

    /// `cargo test ends_at_the_start -- --ignored --nocapture`, with two accounts in `RICECALL_LOGINS`: somebody comes into the channel and the only
    /// voice there ends while the connection is being made. Whoever speaks next is heard all the same.
    #[test]
    #[ignore = "needs the test stack"]
    fn a_voice_that_ends_at_the_start() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (mut a, mut b) = (Person::sign_in(one), Person::sign_in(two));
        let (_hears, says) = (a.talk(&[]), b.talk(&[]));
        a.enter(&group());
        make_channels(&mut a);
        b.enter(&group());
        let go = |person: &mut Person, name: &str| {
            let channel = person.app.channel_named(name);
            person.app.store.enter_channel(channel, None);
            person.wait("the channel", |app| app.store.channel == channel);
        };
        go(&mut b, "聊天");
        let name = b.app.store.user.name.clone();
        a.wait("the other one", |app| app.member_named(&name).is_some());
        let id = a.app.member_named(&name).unwrap().user.id;
        for after in (0..100).step_by(5) {
            go(&mut a, "遊戲");
            b.app.store.toggle_mic();
            b.wait("the microphone", |app| app.store.has_microphone() && app.voice.round_trip() > 0);
            go(&mut a, "聊天");
            let pass = |a: &mut Person, b: &mut Person, ms: u64| {
                let start = Instant::now();
                while start.elapsed() < Duration::from_millis(ms) {
                    a.turn();
                    b.turn();
                    thread::sleep(Duration::from_millis(1));
                }
            };
            pass(&mut a, &mut b, after);
            b.app.store.toggle_mic();
            b.wait("being without the microphone", |app| !app.store.has_microphone());
            pass(&mut a, &mut b, 300);
            b.app.store.toggle_mic();
            b.wait("the microphone", |app| app.store.has_microphone());
            let start = Instant::now();
            while !a.app.is_talking(id) {
                // Less than the time after which a connection is made anew.
                assert!(start.elapsed() < Duration::from_secs(8), "it ended after {after} ms: nobody is heard");
                *says.says.lock().unwrap() = devices::melody(0.25);
                a.turn();
                b.turn();
                thread::sleep(Duration::from_millis(5));
            }
            println!("it ended after {after} ms: heard after {} ms", start.elapsed().as_millis());
            says.says.lock().unwrap().clear();
            b.app.store.toggle_mic();
            b.wait("being without the microphone", |app| !app.store.has_microphone());
            a.wait("silence", |app| !app.is_talking(id));
        }
    }

    /// `cargo test wrong_sounds -- --ignored --nocapture`, with two accounts in `RICECALL_LOGINS`: [`notes_heard`] knows over a real connection that
    /// silence, half of the notes and notes in another order are not the melody.
    #[test]
    #[ignore = "needs the test stack"]
    fn wrong_sounds_are_told_apart() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (mut a, mut b) = (Person::sign_in(one), Person::sign_in(two));
        let (says, hears) = (a.talk(&[]), b.talk(&[]));
        for person in [&mut a, &mut b] {
            person.enter(&group());
            let channel = person.app.channel_named("聊天");
            person.app.store.enter_channel(channel, None);
            person.wait("the channel", |app| app.store.channel == channel);
        }
        a.app.store.toggle_mic();
        a.wait("the microphone", |app| app.store.has_microphone());
        let id = {
            let name = a.app.store.user.name.clone();
            b.wait("the other one", |app| app.member_named(&name).is_some());
            b.app.member_named(&name).unwrap().user.id
        };
        let start = Instant::now();
        while !b.app.is_talking(id) {
            assert!(start.elapsed() < Duration::from_secs(10), "nothing is heard");
            *says.says.lock().unwrap() = devices::melody(0.25);
            a.turn();
            b.turn();
            thread::sleep(Duration::from_millis(5));
        }
        says.says.lock().unwrap().clear();
        b.wait("silence before", |app| !app.is_talking(id));

        let melody = devices::melody(2.0);
        let notes: Vec<&[Frame]> = melody.chunks(12_000).collect();
        let silence = vec![[0.0; 2]; 12_000];
        let half = notes.iter().enumerate().flat_map(|(place, note)| if place % 2 == 0 { note.to_vec() } else { silence.clone() }).collect();
        let shuffled = [4, 2, 7, 0, 6, 1, 3, 5].iter().flat_map(|place| notes[*place].to_vec()).collect();
        for (what, sound, is_right) in [("the melody", melody.clone(), true), ("silence", silence.repeat(8), false), ("half of the notes", half, false), ("another order", shuffled, false)] {
            hears.heard.as_ref().unwrap().lock().unwrap().clear();
            *says.says.lock().unwrap() = sound;
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(3) {
                a.turn();
                b.turn();
                thread::sleep(Duration::from_millis(5));
            }
            let heard = std::mem::take(&mut *hears.heard.as_ref().unwrap().lock().unwrap());
            let same = notes_heard(&melody, &heard);
            println!("{what}: {same} of 16 notes");
            assert_eq!(same >= 14, is_right, "{what}: {same} of 16 notes");
        }
    }

    /// `cargo test seldom_said -- --ignored --nocapture`, with two accounts in `RICECALL_LOGINS`: the bit rate of a channel,
    /// a new token, and an announcement with pictures.
    #[test]
    #[ignore = "needs the test stack"]
    fn what_is_seldom_said() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (middle, detour) = (Middleman::start(), Detour::start());
        let mut a = Person::sign_in(one);
        let picture = a.upload_picture();
        show_in_announcements(&middle, &picture);
        let mut b = Person::sign_in_at(two, &middle.address());

        // Announcements with pictures
        b.wait("the announcement", |app| app.store.announcements.iter().any(|announcement| announcement.image == picture));
        for address in [picture.clone(), format!("{picture}&text")] {
            b.wait("its picture", |_| assets::web_size(&address).is_some_and(|size| size.x == 900.0));
        }

        // A louder or better sound for everybody in the channel
        let _says = b.talk(&devices::melody(60.0));
        for person in [&mut a, &mut b] {
            person.enter(&group());
            let channel = person.app.channel_named("聊天");
            person.app.store.enter_channel(channel, None);
            person.wait("the channel", |app| app.store.channel == channel);
        }
        b.app.store.toggle_mic();
        b.wait("the connection for speaking", |app| app.voice.round_trip() > 0 && app.voice.is_talking());
        let channel = a.app.store.channel;
        let was = a.app.store.current_channel().bitrate;
        let mut rates = Vec::new();
        for bitrate in [64_000, 256_000, 64_000, was] {
            a.app.store.change_channel(channel, |channel| channel.bitrate = bitrate);
            for person in [&mut a, &mut b] {
                person.wait("the bit rate", |app| app.store.current_channel().bitrate == bitrate);
            }
            for _ in 0..10 {
                b.settle();
            }
            detour.take_sent();
            let start = Instant::now();
            for _ in 0..20 {
                b.settle();
            }
            rates.push((detour.take_sent() * 8) as f32 / start.elapsed().as_secs_f32() / 1000.0);
            println!("a channel of {bitrate}: {:.0} kbit/s on the way", rates.last().unwrap());
        }
        assert!(rates[1] > rates[0] * 1.5 && rates[2] < rates[1] / 1.5, "{rates:?}");
        b.app.store.toggle_mic();

        // The service has a new token. Requests use it at once, and the next connection too.
        let (account, password) = two.split_once(':').unwrap();
        let old = middle.tokens("/socket.io/").pop().unwrap();
        // Tokens of the same second are the same.
        let new = loop {
            let data = Service::new(&Address::parse("http://localhost:4500").unwrap()).post("/account/login", &json!({ "account": account, "password": password, "version": APP_VERSION })).unwrap();
            let new = data["token"].as_str().unwrap().to_owned();
            if new != old {
                break new;
            }
            thread::sleep(Duration::from_secs(1));
        };
        middle.say("tokenUpdate", json!({ "token": new }));
        b.wait("the new token", |app| *app.store.live.as_ref().unwrap().link.service.token.lock().unwrap() == new);
        b.app.load_user();
        b.settle();
        assert!(middle.tokens("/user").pop().unwrap() == new, "the request used the old token");
        middle.cut(true);
        b.wait("that the connection is lost", |app| app.offline_since.is_some());
        middle.cut(false);
        b.wait("the connection", |app| app.offline_since.is_none());
        assert!(middle.tokens("/socket.io/").pop().unwrap() == new, "the connection used the old token");
        b.wait("the voice group", |app| app.store.server.is_some());
    }

    /// `cargo test over_https -- --ignored --nocapture`, with two accounts in `RICECALL_LOGINS`.
    #[test]
    #[ignore = "needs the test stack"]
    fn everything_over_https() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (middle, identity) = (Middleman::start(), Identity::new("localhost", false));
        let certificate = identity.certificate.clone();
        let address = middle.encrypt(identity);

        // As the program would: nobody vouches for this certificate, so the password never leaves.
        let mut refused = Person::try_to_sign_in(one, &address);
        refused.wait_long("being refused", 30, |app| app.screen == Screen::Login);
        assert!(refused.app.popups().any(|(_, popup)| popup.dialog_text().is_some()));
        assert_eq!(middle.count(), 0);

        tls::tests::trust(certificate);
        let (mut a, mut b) = (Person::sign_in_at(one, &address), Person::sign_in_at(two, &address));
        let picture = a.upload_picture();
        a.wait("the picture", |_| assets::web_size(&picture).is_some());
        let (says, _hears) = (a.talk(&[]), b.talk(&[]));
        for person in [&mut a, &mut b] {
            person.enter(&group());
            let channel = person.app.channel_named("聊天");
            person.app.store.enter_channel(channel, None);
            person.wait("the channel", |app| app.store.channel == channel);
        }
        let name = a.app.store.user.name.clone();
        b.wait("seeing the other", |app| app.member_named(&name).is_some());
        let speaker = b.app.member_named(&name).unwrap().user.id;
        // The service takes ten messages in five seconds.
        for index in 0..8 {
            a.app.store.send_channel_message(&format!("{index} {}", "很長的訊息".repeat(150)));
        }
        b.wait("the messages", |app| app.store.messages.iter().any(|message| message.content.starts_with("7 ")));
        a.app.store.toggle_mic();
        a.wait("the connection for speaking", |app| app.voice.round_trip() > 0);
        *says.says.lock().unwrap() = devices::melody(1.0);
        b.wait("the voice", |app| app.is_talking(speaker));
        middle.cut(true);
        b.wait("that the connection is lost", |app| app.offline_since.is_some());
        middle.cut(false);
        b.wait("the connection", |app| app.offline_since.is_none());
        println!("{} requests, all over HTTPS", middle.count());
    }

    /// Gives every announcement a picture, above its text and in it.
    fn show_in_announcements(middle: &Middleman, picture: &str) {
        let picture = picture.to_owned();
        middle.change("/announcements", move |announcements| {
            for announcement in announcements.as_array_mut().unwrap() {
                announcement["attachmentUrl"] = json!(picture);
                announcement["content"] = json!(format!("{}\n\n![圖]({picture}&text)\n\n圖片下面的字", announcement["content"].as_str().unwrap()));
            }
        });
    }

    /// Stands between the service and an App that is started by hand, at port 4600: `cargo test stand_between -- --ignored`.
    #[test]
    #[ignore = "waits for an App"]
    fn stand_between() {
        let login = std::env::var("RICECALL_LOGIN").expect("RICECALL_LOGIN");
        let picture = Person::sign_in(&login).upload_picture();
        let middle = Middleman::start_at(4600);
        show_in_announcements(&middle, &picture);
        println!("ready");
        thread::sleep(Duration::from_secs(40));
    }

    /// The microphone of this computer, through the service, to somebody whose speaker is pretended. Only its loudness is told.
    #[test]
    #[ignore = "listens to the room"]
    fn a_real_microphone_reaches_the_others() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let (one, two) = logins.split_once(',').expect("two accounts");
        let (mut a, mut b) = (Person::sign_in(one), Person::sign_in(two));
        let hears = b.talk(&[]);
        a.app.voice = Voice::start(&Context::default(), Hardware::Computer);
        // Five times as loud and without a threshold, so that a quiet room is enough.
        for (name, value) in [("isMicrophoneAmplificationEnabled", 1), ("micVolume", 100), ("voiceThreshold", -2), ("isEchoCancellationEnabled", 1), ("isNoiseCancellationEnabled", 0), ("isVoiceActivated", 1)] {
            a.app.settings.set(name, value);
        }
        for person in [&mut a, &mut b] {
            person.enter(&group());
            let channel = person.app.channel_named("聊天");
            person.app.store.enter_channel(channel, None);
            person.wait("the channel", |app| app.store.channel == channel);
        }
        a.app.store.toggle_mic();
        a.wait("the microphone", |app| app.store.has_microphone() && app.voice.round_trip() > 0);
        let start = Instant::now();
        let mut most = 0;
        while start.elapsed() < Duration::from_secs(6) {
            a.settle();
            b.turn();
            most = most.max(a.app.voice.percent());
        }
        a.app.store.toggle_mic();
        a.wait("being without the microphone", |app| !app.store.has_microphone() && !app.voice.is_talking());
        let heard = std::mem::take(&mut *hears.heard.as_ref().unwrap().lock().unwrap());
        let top = heard.iter().flatten().fold(0.0_f32, |top, side| top.max(side.abs()));
        let sounding = heard.iter().filter(|frame| frame[0].abs() > 0.0005).count();
        println!("note: the microphone was at most at {most} %; the other heard {sounding} frames with sound, the loudest {top:.4}");
        assert!(top > 0.0);
    }

    /// The other side for taking pictures: signs in as the second account, talks for a while and leaves.
    #[test]
    #[ignore = "needs the test stack"]
    fn companion() {
        let logins = std::env::var("RICECALL_LOGINS").expect("RICECALL_LOGINS");
        let mut person = Person::sign_in(logins.split_once(',').expect("two accounts").1);
        person.talk(&devices::melody(25.0));
        person.enter(&group());
        person.app.store.toggle_mic();
        let me = person.app.store.user.id;
        let (mut greeted, mut last) = (Vec::new(), Instant::now());
        while person.start.elapsed() < Duration::from_secs(25) {
            person.settle();
            greeted.retain(|id| person.app.store.member(*id).is_some());
            let others: Vec<Id> = person.app.store.members.iter().map(|member| member.user.id).filter(|id| *id != me && !greeted.contains(id)).collect();
            for id in others {
                let channel = person.app.store.member(id).and_then(|member| member.channel).unwrap_or(0);
                if channel != person.app.store.channel {
                    person.app.store.enter_channel(channel, None);
                    person.wait("being with them", |app| app.store.channel == channel);
                    person.app.store.toggle_mic();
                }
                person.settle();
                person.app.store.send_channel_message("<p>嗨，歡迎！<strong>粗體</strong>和<a href=\"https://example.com\">連結</a></p>");
                person.app.store.send_channel_message("<p>第二句</p>");
                person.app.store.broadcast(None, "五分鐘後開始".into());
                person.app.store.send_direct_message(id, "<p>在嗎？</p>");
                let picture = image::RgbaImage::from_fn(420, 260, |x, y| image::Rgba([(x / 2) as u8, 120, (y / 2) as u8 + 80, 255]));
                person.app.send_picture("test", "sample.png".to_owned(), assets::png(&picture));
                person.wait("the uploaded picture", |app| !app.inputs.get("test").is_empty());
                let html = rich::to_html(&person.app.inputs.rich("test"));
                person.app.inputs.set("test", "");
                person.app.store.send_direct_message(id, &html);
                person.app.store.send_channel_message(&html);
                greeted.push(id);
                last = Instant::now();
            }
            if !greeted.is_empty() && last.elapsed() > Duration::from_secs(8) {
                break;
            }
        }
        person.app.store.leave_server();
        person.wait("being out", |app| app.store.server.is_none());
    }
}
