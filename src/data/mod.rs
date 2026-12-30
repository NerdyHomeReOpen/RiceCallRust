//! What the screens show, and the changes a user can make to it.
//!
//! Screens only read [`Store`] and call its methods. Without a service [`fake`] fills it and changes apply right here;
//! with one, [`live`] fills it from what the service sends, and changes are requests to it.

use crate::voice::devices::Device;

mod changes;
mod fake;
pub mod live;
pub mod sample;
pub mod time;
pub mod wire;

pub use fake::store as fake_store;
pub use sample::store as sample_store;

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

    /// Column of the status picture in `user_state.png`.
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

#[derive(Clone, Debug, Default)]
pub struct Badge {
    pub name: String,
    pub description: String,
    pub icon: String,
    /// The name of its owner in the description.
    pub nickname: String,
    /// `None` for ever.
    pub shown_until: Option<i64>,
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
    /// Works for RiceCall.
    pub is_verified: bool,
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

impl ServerKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::Entertainment => "entertainment",
            Self::Other => "other",
        }
    }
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
    pub is_official: bool,
    /// It may use the show room.
    pub has_show: bool,
    // The signed-in user's relation to the voice group
    pub is_owned: bool,
    pub is_recent: bool,
    /// When the user was there for the last time, in milliseconds.
    pub last_visit: i64,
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
    /// Its number among the channels of the same category, as the service keeps it.
    pub order: u32,
    pub is_lobby: bool,
    pub is_reception: bool,
    /// What the signed-in user may do in this channel, if that is more than in the whole voice group.
    pub permission: u8,
    pub visibility: Visibility,
    pub voice_mode: VoiceMode,
    /// Four characters that let people in when the channel is private.
    pub password: String,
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
    /// In the list of a channel, `permission` is only for the channel. This one also counts the voice group.
    pub highest: u8,
    pub contribution: u32,
    pub joined_at: i64,
    pub channel: Option<Id>,
    /// When the member came into the channel, in milliseconds.
    pub entered_at: i64,
    pub is_text_muted: bool,
    pub is_voice_muted: bool,
    pub is_speaking: bool,
    /// Until when the member may not come back into the voice group; -1 is for good.
    pub blocked_until: Option<i64>,
    /// The same for one channel.
    pub channel_block: Option<(Id, i64)>,
}

/// Whether a block that ends at `until` still counts.
fn is_ahead(until: i64) -> bool {
    until == -1 || until > time::now()
}

impl Member {
    pub fn is_blocked(&self) -> bool {
        self.blocked_until.is_some_and(is_ahead)
    }

    pub fn is_blocked_in(&self, channel: Id) -> bool {
        self.channel_block.is_some_and(|(id, until)| id == channel && is_ahead(until))
    }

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
    /// Whom a notice is about.
    pub about: Option<Id>,
}

/// The sender as they were when the message was sent.
#[derive(Clone, Debug)]
pub struct Sender {
    pub id: Id,
    pub name: String,
    pub gender: Gender,
    pub permission: u8,
    pub vip: u32,
}

#[derive(Clone, Debug)]
pub struct Announcement {
    pub id: i64,
    pub title: String,
    pub image: String,
    pub content: String,
    pub category: String,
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
    /// As they were then; they may have left since.
    pub member: Member,
    pub from: Option<Id>,
    pub to: Option<Id>,
    pub at: i64,
}

/// One page of old messages, the oldest first.
#[derive(Default)]
pub struct History {
    /// What it answers; another choice needs another page.
    pub question: String,
    pub messages: Vec<Message>,
    pub total: usize,
    pub page_size: usize,
}

/// The voice groups on a profile; `None` when the user does not show the list.
#[derive(Clone, Debug, Default)]
pub struct SharedServers {
    pub recent: Option<Vec<Server>>,
    pub joined: Option<Vec<Server>>,
    pub favorite: Option<Vec<Server>>,
}

/// Someone of the team, for the "about" popup.
pub struct Staff {
    pub title: &'static str,
    pub contact: &'static str,
    pub ricecall: &'static str,
    pub github: &'static str,
    pub discord: &'static str,
}

pub struct Notice {
    pub id: i64,
    pub content: String,
}

#[derive(Default)]
pub struct Store {
    /// The session with Main Service; `None` with made-up data.
    pub live: Option<live::Live>,
    pub user: User,
    /// What the user may do everywhere; more than a guest only for the staff.
    pub global_permission: u8,
    pub friends: Vec<Friend>,
    pub friend_groups: Vec<FriendGroup>,
    pub activities: Vec<Activity>,
    pub friend_applications: Vec<Application>,
    pub invitations: Vec<Invitation>,
    pub announcements: Vec<Announcement>,
    /// Notices of the system, the newest last, and those that the user has closed.
    pub notices: Vec<Notice>,
    pub closed_notices: std::collections::HashSet<i64>,
    /// When a voice group became a favourite, in milliseconds, while the user is told so.
    pub favorite_added_at: Option<u128>,
    pub servers: Vec<Server>,
    /// What the last search found.
    pub found: Found,
    /// Recommended to everybody, in this order.
    pub recommended: Vec<Id>,
    /// The voice group and channel the user is in.
    pub server: Option<Id>,
    pub channel: Id,
    pub channels: Vec<Channel>,
    /// Everybody in the voice group; with a service only those who are online.
    pub members: Vec<Member>,
    /// With a service, all members for the settings of the voice group or of a channel.
    pub server_roster: Vec<Member>,
    pub channel_roster: Vec<Member>,
    pub roster_applications: Vec<Application>,
    /// People who are in none of the other lists.
    pub others: Vec<User>,
    /// What other people show on their profile.
    pub shared: std::collections::HashMap<Id, SharedServers>,
    pub member_applications: Vec<Application>,
    /// What the user wrote with applications and invitations that wait for an answer: to become a member of a voice group, to become the friend of a
    /// user, and to invite a user into a voice group.
    pub applied: std::collections::HashMap<Id, String>,
    pub asked: std::collections::HashMap<Id, String>,
    pub invited: std::collections::HashMap<(Id, Id), String>,
    /// The page of old messages that is shown, with a service.
    pub history: Option<History>,
    pub channel_events: Vec<ChannelEvent>,
    pub messages: Vec<Message>,
    /// When the user came into the channel and last wrote there; guests have to wait after both.
    pub channel_joined_at: i64,
    pub last_message_at: i64,
    /// The latest notice over the message field.
    pub action_message: Option<Message>,
    /// When that notice goes away by itself.
    pub action_ends_at: Option<i64>,
    pub direct_messages: Vec<(Id, Message)>,
    /// Users waiting for or holding the microphone, in order; the first one speaks.
    pub queue: Vec<Id>,
    /// How many at its start speak without taking a turn.
    pub queue_direct: usize,
    /// How many seconds the first one still has, -1 without an end. Made-up data has none.
    pub queue_left: Option<i64>,
    /// Only moderators let the next one speak.
    pub is_queue_controlled: bool,
    pub latency: u32,
    pub staff: Vec<Staff>,
    /// Microphones and speakers, the usual one first.
    pub input_devices: Vec<Device>,
    pub output_devices: Vec<Device>,
}

/// Voice groups that fit what was typed.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Found {
    pub query: String,
    /// Its number is exactly what was typed.
    pub exact: Option<Id>,
    /// The others that the user has something to do with, and the rest.
    pub own: Vec<Id>,
    pub others: Vec<Id>,
}

impl Found {
    /// Each result has its id, the numbers it can be found with, the usual one first, and whether it is one of the user's.
    pub fn new(query: &str, mut results: Vec<(Id, [String; 2], bool)>) -> Self {
        // Those with the text in their number come first.
        results.sort_by_key(|(_, numbers, _)| !numbers[0].contains(query));
        let mut found = Self { query: query.to_owned(), ..Default::default() };
        for (id, numbers, is_own) in results {
            if numbers.iter().any(|number| number == query) {
                found.exact = Some(id);
            } else if is_own {
                found.own.push(id);
            } else {
                found.others.push(id);
            }
        }
        found
    }

    pub fn is_empty(&self) -> bool {
        self.exact.is_none() && self.own.is_empty() && self.others.is_empty()
    }
}

/// The most characters a member may write in a channel at once.
const MEMBER_TEXT_MAX: usize = 3000;

impl Store {
    /// The newest notice that the user has not closed.
    pub fn shown_notice(&self) -> Option<&Notice> {
        self.notices.iter().rev().find(|notice| !self.closed_notices.contains(&notice.id))
    }

    pub fn server_by_id(&self, id: Id) -> Option<&Server> {
        self.servers.iter().find(|server| server.id == id)
    }

    /// The voice group the user is in; an empty one when they are in none.
    pub fn current_server(&self) -> Server {
        self.server.and_then(|id| self.server_by_id(id)).cloned().unwrap_or_default()
    }

    /// What the user may do in the voice group they are in.
    pub fn level(&self) -> u8 {
        self.global_permission.max(self.current_server().permission)
    }

    /// What the user may do in one of its channels.
    pub fn level_in(&self, channel: Id) -> u8 {
        self.level().max(self.channel_by_id(channel).map_or(0, |channel| channel.permission))
    }

    /// The people whom somebody with this level may move or take out, among these.
    pub fn movable(&self, members: &[&Member], level: u8) -> Vec<Id> {
        members.iter().filter(|member| member.user.id != self.user.id && member.permission <= level).map(|member| member.user.id).collect()
    }

    pub fn channel_by_id(&self, id: Id) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }

    pub fn current_channel(&self) -> Channel {
        self.channel_by_id(self.channel).cloned().unwrap_or_default()
    }

    /// Who is in a channel; the one who came last stands first.
    pub fn members_in(&self, channel: Id) -> Vec<&Member> {
        let mut members: Vec<&Member> = self.members.iter().filter(|member| member.channel == Some(channel)).collect();
        members.sort_by_key(|member| std::cmp::Reverse(member.entered_at));
        members
    }

    pub fn online_count(&self) -> usize {
        self.members.iter().filter(|member| member.channel.is_some()).count()
    }

    pub fn member(&self, id: Id) -> Option<&Member> {
        self.members.iter().chain(&self.server_roster).chain(&self.channel_roster).find(|member| member.user.id == id)
    }

    pub fn member_mut(&mut self, id: Id) -> Option<&mut Member> {
        self.members.iter_mut().find(|member| member.user.id == id)
    }

    /// Members and blocked people for the settings of a voice group.
    pub fn members_of(&self, server: Id) -> &[Member] {
        match &self.live {
            None => &self.members,
            Some(live) if live.roster_server == server => &self.server_roster,
            _ => &[],
        }
    }

    /// The same for a channel, with what they may do there.
    pub fn members_of_channel(&self, channel: Id) -> &[Member] {
        match &self.live {
            None => &self.members,
            Some(live) if live.roster_channel == channel => &self.channel_roster,
            _ => &[],
        }
    }

    /// Who wants to become a member, for the settings of a voice group.
    pub fn applications_of(&self, server: Id) -> &[Application] {
        match &self.live {
            None => &self.member_applications,
            Some(live) if live.roster_server == server => &self.roster_applications,
            _ => &[],
        }
    }

    /// What the user may do in a voice group.
    pub fn level_of(&self, server: &Server) -> u8 {
        self.global_permission.max(server.permission)
    }

    /// A member of this voice group.
    pub fn member_of(&self, server: Id, id: Id) -> Option<&Member> {
        let here = if self.server == Some(server) { &self.members[..] } else { &[] };
        let rosters = self.members_of(server).iter().chain(if self.server == Some(server) { &self.channel_roster[..] } else { &[] });
        here.iter().chain(rosters).find(|member| member.user.id == id)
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
            .chain(self.members.iter().chain(&self.server_roster).chain(&self.channel_roster).map(|member| &member.user))
            .chain(self.friend_applications.iter().map(|application| &application.sender))
            .chain(self.member_applications.iter().chain(&self.roster_applications).map(|application| &application.sender))
            .chain(&self.others)
            .find(|user| user.id == id)
    }

    pub fn is_friend(&self, id: Id) -> bool {
        self.friend(id).is_some_and(|friend| friend.relation == Relation::Friend)
    }

    /// The signed-in user sees all of their own voice groups; other people choose what they show.
    pub fn shared_servers(&self, id: Id) -> SharedServers {
        let list = |filter: &dyn Fn(&Server) -> bool| -> Vec<Server> {
            let mut servers: Vec<Server> = self.servers.iter().filter(|server| filter(server)).cloned().collect();
            servers.sort_by_key(|server| std::cmp::Reverse(server.permission));
            servers
        };
        if id == self.user.id {
            let mut recent = list(&|server| server.is_recent);
            recent.sort_by_key(|server| std::cmp::Reverse(server.last_visit));
            recent.truncate(4);
            return SharedServers {
                recent: Some(recent),
                joined: Some(list(&|server| (permission::MEMBER..permission::SERVER_ADMIN).contains(&server.permission))),
                favorite: Some(list(&|server| server.is_favorite && server.permission < permission::SERVER_ADMIN)),
            };
        }
        if let Some(shared) = self.shared.get(&id) {
            return shared.clone();
        }
        if self.is_live() {
            // Until the answer is here nothing is said to be hidden.
            return SharedServers { recent: Some(Vec::new()), joined: Some(Vec::new()), favorite: Some(Vec::new()) };
        }
        let some = |step: Id| list(&|server| (server.id + id).is_multiple_of(step));
        SharedServers {
            recent: Some(some(4).into_iter().take(4).collect()),
            joined: (id % 5 != 0).then(|| some(3)),
            favorite: (id % 2 != 0).then(Vec::new),
        }
    }

    /// The most characters the user may write in the channel at once.
    pub fn text_max(&self) -> usize {
        if self.level_in(self.channel) < permission::MEMBER { self.current_channel().guest_text_max as usize } else { MEMBER_TEXT_MAX }
    }

    /// Whether the user may write in the channel at the moment `now`.
    pub fn may_write(&self, now: i64) -> bool {
        let (channel, permission) = (self.current_channel(), self.level_in(self.channel));
        let is_guest = permission < permission::MEMBER;
        let is_muted = self.member(self.user.id).is_some_and(|member| member.is_text_muted);
        let is_forbidden = channel.forbid_text && permission < permission::CHANNEL_MOD || channel.forbid_guest_text && is_guest;
        let is_too_soon = now - self.channel_joined_at < channel.guest_text_wait.into() || now - self.last_message_at < channel.guest_text_gap.into();
        !is_muted && !is_forbidden && !(is_guest && is_too_soon)
    }

    pub fn find_user(&self, query: &str) -> Option<&User> {
        let people = self.friends.iter().map(|friend| &friend.user).chain(self.members.iter().map(|member| &member.user));
        let people = people.chain(self.friend_applications.iter().map(|application| &application.sender));
        std::iter::once(&self.user).chain(people).find(|user| user.name == query || user.display_id == query)
    }

    /// Place in the microphone queue; 0 is speaking. Without a queue everyone who took the microphone speaks.
    pub fn queue_position(&self) -> Option<usize> {
        let place = self.queue.iter().position(|id| *id == self.user.id)?.saturating_sub(self.queue_direct);
        Some(if self.current_channel().voice_mode == VoiceMode::Queue { place } else { 0 })
    }

    /// Only moderators may speak right now, and the user is none.
    pub fn is_held_back(&self) -> bool {
        self.is_queue_controlled && self.level_in(self.channel) < permission::CHANNEL_MOD
    }

    /// Whether the user's voice should reach the channel.
    pub fn has_microphone(&self) -> bool {
        self.queue_position() == Some(0) && !self.is_held_back()
    }

    /// The service's name for a user, empty for made-up ones.
    pub fn name_of(&self, id: Id) -> String {
        self.live.as_ref().map_or_else(String::new, |live| live.ids.name(id).to_owned())
    }
}
