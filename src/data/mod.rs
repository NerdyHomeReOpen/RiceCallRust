//! What the screens show, and the changes a user can make to it.
//!
//! Screens only read [`Store`] and call its methods, so a real connection can replace [`fake`] later:
//! it fills the same fields from the server's answers and sends the changes instead of applying them here.

mod fake;
pub mod time;

pub use fake::store as fake_store;

/// Permission levels, as in `shared/enums.ts` of the App.
pub mod permission {
    pub const GUEST: u8 = 1;
    pub const MEMBER: u8 = 2;
    pub const CHANNEL_MOD: u8 = 3;
    pub const CHANNEL_ADMIN: u8 = 4;
    pub const SERVER_ADMIN: u8 = 5;
    pub const SERVER_OWNER: u8 = 6;
    pub const STAFF: u8 = 7;
    pub const SUPER_ADMIN: u8 = 8;

    /// The translation key of a level's name.
    pub fn key(level: u8) -> &'static str {
        match level {
            GUEST => "guest",
            MEMBER => "member",
            CHANNEL_MOD => "channel-mod",
            CHANNEL_ADMIN => "channel-admin",
            SERVER_ADMIN => "server-admin",
            SERVER_OWNER => "server-owner",
            STAFF => "staff",
            SUPER_ADMIN => "super-admin",
            _ => "unknown-user",
        }
    }
}

pub type Id = u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
    #[default]
    Online,
    Dnd,
    Idle,
    Gn,
    Offline,
}

impl Status {
    pub const CHOICES: [Self; 4] = [Self::Online, Self::Dnd, Self::Idle, Self::Gn];

    /// Column of the status picture in `user_state.svg`.
    pub fn column(self) -> f32 {
        match self {
            Self::Dnd => 1.0,
            Self::Idle => 2.0,
            Self::Gn => 3.0,
            Self::Online | Self::Offline => 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Gender {
    #[default]
    Male,
    Female,
}

impl Gender {
    pub fn key(self) -> &'static str {
        match self {
            Self::Male => "male",
            Self::Female => "female",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Badge {
    pub name: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct User {
    pub id: Id,
    pub display_id: String,
    pub name: String,
    pub avatar: String,
    pub signature: String,
    pub about: String,
    pub country: String,
    pub level: u32,
    pub vip: u32,
    pub xp: u32,
    pub required_xp: u32,
    pub birthday: (i32, u32, u32),
    pub status: Status,
    pub gender: Gender,
    pub badges: Vec<Badge>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Relation {
    #[default]
    Stranger,
    Pending,
    Friend,
}

#[derive(Clone, Debug)]
pub struct Friend {
    pub user: User,
    pub note: String,
    pub relation: Relation,
    pub is_blocked: bool,
    pub group: Option<Id>,
    /// Name of the voice group the friend is in.
    pub server: Option<Id>,
}

#[derive(Clone, Debug)]
pub struct FriendGroup {
    pub id: Id,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Activity {
    pub user: User,
    pub content: String,
    pub at: i64,
}

/// A friend or member application: who asks, with which words and when.
#[derive(Clone, Debug)]
pub struct Application {
    pub sender: User,
    pub description: String,
    pub at: i64,
}

#[derive(Clone, Debug)]
pub struct Invitation {
    pub server: Id,
    pub description: String,
    pub at: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ServerKind {
    Game,
    Entertainment,
    #[default]
    Other,
}

#[derive(Clone, Debug, Default)]
pub struct Server {
    pub id: Id,
    pub name: String,
    pub avatar: String,
    pub announcement: String,
    pub apply_notice: String,
    pub description: String,
    pub display_id: String,
    pub slogan: String,
    pub level: u32,
    pub wealth: u32,
    pub receive_apply: bool,
    pub is_verified: bool,
    pub kind: ServerKind,
    pub visibility: &'static str,
    pub founded_at: i64,
    pub online: u32,
    pub is_recommended: bool,
    pub is_official: bool,
    // The signed-in user's relation to the voice group
    pub is_owned: bool,
    pub is_recent: bool,
    pub is_favorite: bool,
    pub permission: u8,
    pub contribution: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Visibility {
    #[default]
    Public,
    Member,
    Private,
    Readonly,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum VoiceMode {
    #[default]
    Free,
    Admin,
    Queue,
}

impl VoiceMode {
    pub fn key(self) -> &'static str {
        match self {
            Self::Free => "free-speech",
            Self::Admin => "admin-speech",
            Self::Queue => "queue-speech",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Channel {
    pub id: Id,
    pub name: String,
    pub announcement: String,
    pub is_category: bool,
    pub category: Option<Id>,
    pub is_lobby: bool,
    pub is_reception: bool,
    pub visibility: Visibility,
    pub voice_mode: VoiceMode,
    pub user_limit: u32,
    pub bitrate: u32,
    pub queue_seconds: u32,
    pub guest_text_gap: u32,
    pub guest_text_wait: u32,
    pub guest_text_max: u32,
    pub forbid_text: bool,
    pub forbid_queue: bool,
    pub forbid_guest_text: bool,
    pub forbid_guest_voice: bool,
    pub forbid_guest_queue: bool,
    pub forbid_guest_url: bool,
}

/// A member of the current voice group; `channel` is where they are, `None` when they are not connected.
#[derive(Clone, Debug)]
pub struct Member {
    pub user: User,
    pub nickname: Option<String>,
    pub permission: u8,
    pub contribution: u32,
    pub joined_at: i64,
    pub channel: Option<Id>,
    pub is_text_muted: bool,
    pub is_voice_muted: bool,
    pub is_speaking: bool,
    pub is_blocked: bool,
}

impl Member {
    pub fn display_name(&self) -> &str {
        self.nickname.as_deref().unwrap_or(&self.user.name)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MessageKind {
    General,
    Info,
    Warn,
    Event,
    Alert,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub kind: MessageKind,
    pub sender: Option<Sender>,
    /// The App's Markdown: `:1:` is an emoji, `**bold**`, links and so on.
    pub content: String,
    pub at: i64,
}

/// The sender as they were when the message was sent.
#[derive(Clone, Debug)]
pub struct Sender {
    pub id: Id,
    pub name: String,
    pub gender: Gender,
    pub permission: u8,
    pub vip: u32,
    pub avatar: String,
}

#[derive(Clone, Debug)]
pub struct Announcement {
    pub title: String,
    pub image: String,
    pub content: String,
    pub category: &'static str,
    pub at: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventKind {
    Join,
    Move,
    Leave,
}

#[derive(Clone, Debug)]
pub struct ChannelEvent {
    pub kind: EventKind,
    pub member: Id,
    pub from: Option<Id>,
    pub to: Option<Id>,
    pub at: i64,
}

pub struct Store {
    pub user: User,
    pub accounts: Vec<String>,
    pub friends: Vec<Friend>,
    pub friend_groups: Vec<FriendGroup>,
    pub activities: Vec<Activity>,
    pub friend_applications: Vec<Application>,
    pub invitations: Vec<Invitation>,
    pub announcements: Vec<Announcement>,
    pub servers: Vec<Server>,
    /// The voice group and channel the user is in.
    pub server: Option<Id>,
    pub channel: Id,
    pub channels: Vec<Channel>,
    pub members: Vec<Member>,
    pub member_applications: Vec<Application>,
    pub channel_events: Vec<ChannelEvent>,
    pub messages: Vec<Message>,
    /// The latest notice over the message field.
    pub action_message: Option<Message>,
    pub direct_messages: Vec<(Id, Message)>,
    /// Users waiting for or holding the microphone, in order; the first one speaks.
    pub queue: Vec<Id>,
    pub latency: u32,
}

impl Store {
    pub fn server_by_id(&self, id: Id) -> Option<&Server> {
        self.servers.iter().find(|server| server.id == id)
    }

    /// The voice group the user is in; an empty one when they are in none.
    pub fn current_server(&self) -> Server {
        self.server.and_then(|id| self.server_by_id(id)).cloned().unwrap_or_default()
    }

    pub fn channel_by_id(&self, id: Id) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }

    pub fn current_channel(&self) -> Channel {
        self.channel_by_id(self.channel).cloned().unwrap_or_default()
    }

    pub fn members_in(&self, channel: Id) -> impl Iterator<Item = &Member> {
        self.members.iter().filter(move |member| member.channel == Some(channel))
    }

    pub fn online_count(&self) -> usize {
        self.members.iter().filter(|member| member.channel.is_some()).count()
    }

    pub fn member(&self, id: Id) -> Option<&Member> {
        self.members.iter().find(|member| member.user.id == id)
    }

    pub fn member_mut(&mut self, id: Id) -> Option<&mut Member> {
        self.members.iter_mut().find(|member| member.user.id == id)
    }

    pub fn friend(&self, id: Id) -> Option<&Friend> {
        self.friends.iter().find(|friend| friend.user.id == id)
    }

    pub fn friend_mut(&mut self, id: Id) -> Option<&mut Friend> {
        self.friends.iter_mut().find(|friend| friend.user.id == id)
    }

    /// Anyone the App knows: the user, a friend, a member or someone who applied.
    pub fn user_by_id(&self, id: Id) -> Option<&User> {
        std::iter::once(&self.user)
            .chain(self.friends.iter().map(|friend| &friend.user))
            .chain(self.members.iter().map(|member| &member.user))
            .chain(self.friend_applications.iter().map(|application| &application.sender))
            .chain(self.member_applications.iter().map(|application| &application.sender))
            .find(|user| user.id == id)
    }

    fn sender(&self) -> Sender {
        let member = self.member(self.user.id);
        Sender {
            id: self.user.id,
            name: member.map_or(self.user.name.as_str(), Member::display_name).to_owned(),
            gender: self.user.gender,
            permission: member.map_or(permission::GUEST, |member| member.permission),
            vip: self.user.vip,
            avatar: self.user.avatar.clone(),
        }
    }

    pub fn send_channel_message(&mut self, content: &str) {
        let content = content.trim();
        if !content.is_empty() {
            let message = Message { kind: MessageKind::General, sender: Some(self.sender()), content: content.to_owned(), at: time::now() };
            self.messages.push(message);
        }
    }

    pub fn send_direct_message(&mut self, to: Id, content: &str) {
        let content = content.trim();
        if !content.is_empty() {
            let message = Message { kind: MessageKind::General, sender: Some(self.sender()), content: content.to_owned(), at: time::now() };
            self.direct_messages.push((to, message));
        }
    }

    pub fn join_server(&mut self, id: Id) {
        self.server = Some(id);
        if let Some(server) = self.servers.iter_mut().find(|server| server.id == id) {
            server.is_recent = true;
        }
    }

    pub fn leave_server(&mut self) {
        self.server = None;
    }

    /// An id that nothing has yet.
    fn next_id(&self) -> Id {
        let channels = self.channels.iter().map(|channel| channel.id);
        let groups = self.friend_groups.iter().map(|group| group.id);
        channels.chain(groups).chain(self.servers.iter().map(|server| server.id)).max().unwrap_or(0) + 1
    }

    pub fn create_channel(&mut self, name: String, category: Option<Id>) {
        let id = self.next_id();
        if let Some(parent) = self.channels.iter_mut().find(|channel| Some(channel.id) == category) {
            parent.is_category = true;
        }
        self.channels.push(Channel { id, name, category, ..Default::default() });
    }

    /// Everybody inside goes to the lobby.
    pub fn delete_channel(&mut self, id: Id) {
        let lobby = self.channels.iter().find(|channel| channel.is_lobby).map_or(0, |channel| channel.id);
        let is_gone = |channel: &Channel| channel.id == id || channel.category == Some(id);
        let gone: Vec<Id> = self.channels.iter().filter(|channel| is_gone(channel)).map(|channel| channel.id).collect();
        let inside: Vec<Id> = self.members.iter().filter(|member| member.channel.is_some_and(|id| gone.contains(&id))).map(|member| member.user.id).collect();
        for user in inside {
            self.move_member(user, lobby);
        }
        self.channels.retain(|channel| !gone.contains(&channel.id));
    }

    pub fn create_friend_group(&mut self, name: String) {
        let id = self.next_id();
        self.friend_groups.push(FriendGroup { id, name });
    }

    /// Takes a member out of the voice group; `is_blocked` keeps them out for good.
    pub fn remove_member(&mut self, id: Id, is_blocked: bool) {
        self.queue.retain(|user| *user != id);
        if let Some(member) = self.member_mut(id) {
            member.channel = None;
            member.is_blocked = is_blocked;
        }
    }

    pub fn find_user(&self, query: &str) -> Option<&User> {
        let people = self.friends.iter().map(|friend| &friend.user).chain(self.members.iter().map(|member| &member.user));
        let people = people.chain(self.friend_applications.iter().map(|application| &application.sender));
        std::iter::once(&self.user).chain(people).find(|user| user.name == query || user.display_id == query)
    }

    pub fn apply_friend(&mut self, id: Id) {
        if self.friend(id).is_none()
            && let Some(user) = self.user_by_id(id).cloned()
        {
            self.friends.push(Friend { user, note: String::new(), group: None, relation: Relation::Pending, is_blocked: false, server: None });
        } else if let Some(friend) = self.friend_mut(id) {
            friend.relation = Relation::Pending;
        }
    }

    pub fn approve_friend(&mut self, id: Id, group: Option<Id>, note: String) {
        let Some(index) = self.friend_applications.iter().position(|application| application.sender.id == id) else { return };
        let user = self.friend_applications.remove(index).sender;
        self.friends.retain(|friend| friend.user.id != id);
        self.friends.push(Friend { user, note, group, relation: Relation::Friend, is_blocked: false, server: None });
    }

    pub fn move_member(&mut self, user: Id, to: Id) {
        let from = self.member(user).and_then(|member| member.channel);
        if from == Some(to) || self.channel_by_id(to).is_none_or(|channel| channel.visibility == Visibility::Readonly) {
            return;
        }
        if let Some(member) = self.member_mut(user) {
            member.channel = Some(to);
        }
        if user == self.user.id {
            self.channel = to;
            self.queue.retain(|id| *id != user);
        }
        self.channel_events.insert(0, ChannelEvent { kind: EventKind::Move, member: user, from, to: Some(to), at: time::now() });
    }

    pub fn is_holding_mic(&self) -> bool {
        self.queue.contains(&self.user.id) && self.queue_position() == Some(0)
    }

    /// Place in the microphone queue; 0 is speaking. Without a queue everyone who took the microphone speaks.
    pub fn queue_position(&self) -> Option<usize> {
        let place = self.queue.iter().position(|id| *id == self.user.id)?;
        Some(if self.current_channel().voice_mode == VoiceMode::Queue { place } else { 0 })
    }

    pub fn toggle_mic(&mut self) {
        let user = self.user.id;
        if self.queue.contains(&user) {
            self.queue.retain(|id| *id != user);
        } else {
            self.queue.push(user);
        }
    }
}
