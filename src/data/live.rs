//! What Main Service told about the signed-in user, as it was sent, and from that the fields of [`Store`].
//!
//! Updates only carry what changed, so the original JSON is kept and merged; the screens get fresh copies.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::{
    wire::{self, Ids},
    *,
};
use crate::net::Link;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum List {
    Friends,
    FriendGroups,
    FriendApplications,
    Activities,
    /// Voice groups the user has something to do with.
    Servers,
    /// Voice groups that are only shown: recommended, found, or where a friend is.
    OtherServers,
    Invitations,
    Announcements,
    Notifications,
    // About the voice group the user is in
    Channels,
    Members,
    MemberApplications,
    // About the voice group or channel whose settings are open
    /// All members.
    ServerRoster,
    /// The same with what they may do in one channel.
    ChannelRoster,
    RosterApplications,
}

use List::*;

/// The lists that end when the user leaves the voice group.
const OF_SERVER: [List; 3] = [Channels, Members, MemberApplications];

impl List {
    /// Where an entry says which one it is.
    fn key(self) -> &'static str {
        match self {
            Friends | Members | ServerRoster | ChannelRoster => "/userId",
            FriendApplications | MemberApplications | RosterApplications => "/sender/userId",
            FriendGroups => "/friendGroupId",
            Activities => "/activityId",
            Servers | OtherServers => "/serverId",
            Invitations => "/server/serverId",
            Announcements => "/announcementId",
            Notifications => "/notificationId",
            Channels => "/channelId",
        }
    }

    /// The lists and the name of the id for the events `<stem>Add`, `<stem>Update` and `<stem>Remove`.
    fn of_event(stem: &str) -> (&'static [Self], &'static str) {
        match stem {
            "friend" => (&[Friends], "targetId"),
            "friendGroup" => (&[FriendGroups], "friendGroupId"),
            "friendApplication" => (&[FriendApplications], "senderId"),
            "server" => (&[Servers], "serverId"),
            "serverMember" => (&[ServerRoster, ChannelRoster], "userId"),
            "serverOnlineMember" => (&[Members], "userId"),
            "serverMemberApplication" => (&[MemberApplications, RosterApplications], "userId"),
            "channel" => (&[Channels], "channelId"),
            "channelMember" => (&[ChannelRoster], "userId"),
            "memberInvitation" => (&[Invitations], "serverId"),
            _ => (&[], ""),
        }
    }
}

/// Something that is read from the service as a whole.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    User,
    /// The voice group the user is in, which may be in none of their lists.
    CurrentServer,
    Of(List),
}

/// An event about an entry of a list.
struct Change {
    action: &'static str,
    id: String,
    payload: Value,
}

pub struct Live {
    pub link: Link,
    pub ids: Ids,
    user: Value,
    lists: HashMap<List, Vec<Value>>,
    /// For what is being read, the number of the question and what has changed since. The answer may be older than that.
    readings: HashMap<Part, (u64, Vec<Change>)>,
    questions: u64,
    /// The voice group that [`List::ServerRoster`] is about, and the channel of [`List::ChannelRoster`].
    pub roster_server: Id,
    pub roster_channel: Id,
}

impl Live {
    pub fn new(link: Link) -> Self {
        Self { link, ids: Ids::default(), user: Value::Null, lists: HashMap::new(), readings: HashMap::new(), questions: 0, roster_server: 0, roster_channel: 0 }
    }

    /// A field of the signed-in user, such as `currentServerId`; empty when it is not set.
    pub fn own(&self, name: &str) -> String {
        self.user[name].as_str().unwrap_or_default().to_owned()
    }

    fn list(&self, list: List) -> &[Value] {
        self.lists.get(&list).map_or(&[], Vec::as_slice)
    }

    fn find(&self, list: List, id: &str) -> Option<&Value> {
        self.list(list).iter().find(|entry| entry.pointer(list.key()).is_some_and(|key| key == id))
    }

    /// Puts an entry at the end, in place of the one with the same id.
    fn put(&mut self, list: List, entry: Value) {
        let entries = self.lists.entry(list).or_default();
        let key = entry.pointer(list.key()).cloned();
        entries.retain(|old| old.pointer(list.key()) != key.as_ref());
        entries.push(entry);
    }

    fn change(&mut self, list: List, Change { action, id, payload }: Change) {
        let entries = self.lists.entry(list).or_default();
        let is_it = |entry: &Value| entry.pointer(list.key()).is_some_and(|key| *key == id);
        match action {
            "Add" => self.put(list, payload["data"].clone()),
            "Remove" => entries.retain(|entry| !is_it(entry)),
            _ => entries.iter_mut().filter(|entry| is_it(entry)).for_each(|entry| wire::merge(entry, &payload["update"])),
        }
    }

    #[cfg(test)]
    pub fn last_question_for(&self, part: Part) -> u64 {
        self.readings[&part].0
    }

    /// Keeps a change for the answer that is on its way.
    fn note(&mut self, part: Part, action: &'static str, id: &str, payload: &Value) {
        if let Some((_, changes)) = self.readings.get_mut(&part) {
            changes.push(Change { action, id: id.to_owned(), payload: payload.clone() });
        }
    }
}

impl Store {
    /// An empty store for a session with the service. What belongs to this computer or never changes is kept.
    pub fn for_service(link: Link, old: Self) -> Self {
        Self { live: Some(Live::new(link)), ..Self::signed_out(old) }
    }

    /// What stays after signing out of a service.
    pub fn signed_out(old: Self) -> Self {
        Self { staff: old.staff, input_devices: old.input_devices, output_devices: old.output_devices, ..Default::default() }
    }

    pub fn is_live(&self) -> bool {
        self.live.is_some()
    }

    fn with_live(&mut self, act: impl FnOnce(&mut Self, &mut Live)) {
        if let Some(mut live) = self.live.take() {
            act(self, &mut live);
            self.live = Some(live);
        }
    }

    /// Notes that something is being read. The number belongs to the question.
    pub fn ask_for(&mut self, part: Part) -> u64 {
        let Some(live) = &mut self.live else { return 0 };
        live.questions += 1;
        live.readings.insert(part, (live.questions, Vec::new()));
        live.questions
    }

    /// Without an answer everything stays as it is.
    pub fn no_answer(&mut self, part: Part, question: u64) {
        if let Some(live) = &mut self.live {
            live.readings.retain(|other, (last, _)| *other != part || *last != question);
        }
    }

    /// Takes over what was read and what changed in the meantime. False when it is no longer wanted.
    pub fn answer(&mut self, part: Part, question: u64, value: Value) -> bool {
        let Some(live) = &mut self.live else { return false };
        if live.readings.get(&part).is_none_or(|(last, _)| *last != question) {
            return false;
        }
        let changes = live.readings.remove(&part).map(|(_, changes)| changes).unwrap_or_default();
        match part {
            Part::User => {
                let mut user = value;
                changes.iter().for_each(|change| wire::merge(&mut user, &change.payload));
                self.set_user(user);
            }
            Part::CurrentServer => {
                self.put_all(Servers, json!([value]));
                self.change_all(Servers, changes);
            }
            Part::Of(list) => {
                self.set_list(list, value);
                self.change_all(list, changes);
            }
        }
        true
    }

    fn change_all(&mut self, list: List, changes: Vec<Change>) {
        if changes.is_empty() {
            return;
        }
        self.with_live(|store, live| {
            for change in changes {
                if list == Activities {
                    // The answer may have it already.
                    let user = &change.payload["user"]["userId"];
                    let last = live.list(list).iter().filter(|entry| entry["user"]["userId"] == *user).max_by_key(|entry| entry["occurredAt"].as_i64());
                    if last.is_none_or(|last| last["content"] != change.payload["content"]) {
                        live.put(list, change.payload);
                    }
                } else {
                    live.change(list, change);
                }
            }
            store.fill(live, list);
        });
    }

    pub fn set_user(&mut self, user: Value) {
        self.with_live(|store, live| {
            live.user = user;
            store.fill_user(live);
        });
    }

    pub fn set_list(&mut self, list: List, entries: Value) {
        if let Value::Array(mut entries) = entries {
            self.with_live(|store, live| {
                let here = live.own("currentServerId");
                if list == Servers && !entries.iter().any(|entry| entry["serverId"] == here) {
                    entries.extend(live.find(list, &here).cloned());
                }
                live.lists.insert(list, entries);
                store.fill(live, list);
            });
        }
    }

    /// Adds or replaces entries and leaves the others.
    pub fn put_all(&mut self, list: List, entries: Value) {
        if let Value::Array(entries) = entries {
            self.with_live(|store, live| {
                entries.into_iter().for_each(|entry| live.put(list, entry));
                store.fill(live, list);
            });
        }
    }

    /// The settings of another voice group or channel open: what is known about the last one is not about this one.
    pub fn expect_roster(&mut self, server: Option<Id>, channel: Option<Id>) {
        self.with_live(|store, live| {
            if let Some(server) = server.filter(|server| *server != live.roster_server) {
                live.roster_server = server;
                for list in [ServerRoster, RosterApplications] {
                    live.lists.remove(&list);
                    store.fill(live, list);
                }
            }
            if let Some(channel) = channel.filter(|channel| *channel != live.roster_channel) {
                live.roster_channel = channel;
                live.lists.remove(&ChannelRoster);
                store.fill(live, ChannelRoster);
            }
        });
    }

    /// The voice groups that the service recommends, in its order.
    pub fn set_recommended(&mut self, entries: Value) {
        self.recommended = self.put_named(entries);
    }

    /// Takes over voice groups that are only shown and returns their numbers.
    fn put_named(&mut self, entries: Value) -> Vec<Id> {
        let names: Vec<String> = entries.as_array().into_iter().flatten().filter_map(|entry| entry["serverId"].as_str()).map(str::to_owned).collect();
        self.put_all(OtherServers, entries);
        self.live.as_mut().map(|live| names.iter().map(|name| live.ids.number(name)).collect()).unwrap_or_default()
    }

    /// Keeps the answer to a search.
    pub fn set_found(&mut self, query: &str, entries: Value) {
        let texts: Vec<[String; 2]> = entries.as_array().into_iter().flatten().map(|entry| ["displayId", "specialId"].map(|name| entry[name].as_str().unwrap_or_default().to_owned())).collect();
        let ids = self.put_named(entries);
        let Some(live) = &self.live else { return };
        let results = ids.iter().zip(texts).map(|(id, numbers)| (*id, numbers, live.find(Servers, live.ids.name(*id)).is_some())).collect();
        self.found = Found::new(query, results);
    }

    /// Someone who was found or who wrote, but is in none of the lists.
    pub fn remember(&mut self, user: &Value) -> Id {
        let mut id = 0;
        self.with_live(|store, live| {
            let user = wire::user(&mut live.ids, user);
            id = user.id;
            store.others.retain(|other| other.id != id);
            store.others.push(user);
        });
        id
    }

    /// Forgets the voice group the user was in.
    pub fn clear_server(&mut self) {
        self.with_live(|store, live| {
            live.readings.remove(&Part::CurrentServer);
            for list in OF_SERVER {
                live.readings.remove(&Part::Of(list));
                live.lists.remove(&list);
                store.fill(live, list);
            }
            store.messages.clear();
            store.action_message = None;
            store.queue.clear();
            store.queue_direct = 0;
            store.is_queue_controlled = false;
            store.channel_events.clear();
        });
    }

    /// Takes over an event of the service. The App itself handles those that open or play something.
    pub fn receive(&mut self, name: &str, payloads: &[Value]) {
        self.with_live(|store, live| {
            match name {
                "userUpdate" => payloads.iter().for_each(|payload| store.update_user(live, &payload["update"])),
                "queueMembersSet" => {
                    let mut entries: Vec<&Value> = payloads.iter().collect();
                    entries.sort_by_key(|entry| entry["position"].as_i64());
                    store.queue = entries.iter().map(|entry| live.ids.number(entry["userId"].as_str().unwrap_or_default())).collect();
                    // One entry has position 0; those with -1 speak beside it.
                    store.queue_direct = entries.iter().filter(|entry| entry["position"].as_i64() < Some(0)).count();
                    store.queue_left = entries.iter().find(|entry| entry["position"] == 0).and_then(|entry| entry["leftTime"].as_i64());
                    store.is_queue_controlled = entries.iter().any(|entry| entry["isQueueControlled"] == true);
                }
                "channelMessage" => store.messages.extend(payloads.iter().map(|payload| wire::message(&mut live.ids, payload))),
                "actionMessage" => {
                    if let Some(payload) = payloads.last() {
                        store.action_message = Some(wire::message(&mut live.ids, payload));
                        store.action_ends_at = payload["displaySeconds"].as_i64().map(|seconds| time::now() + seconds);
                    }
                }
                "directMessage" | "shakeWindow" => {
                    for payload in payloads {
                        let with = live.ids.number(partner(payload, &live.own("userId")));
                        store.direct_messages.push((with, wire::message(&mut live.ids, payload)));
                    }
                }
                _ => store.receive_entry(live, name, payloads),
            }
        });
    }

    fn receive_entry(&mut self, live: &mut Live, name: &str, payloads: &[Value]) {
        let Some((stem, action)) = ["Add", "Update", "Remove"].iter().find_map(|action| Some((name.strip_suffix(action)?, *action))) else { return };
        let (lists, id_name) = List::of_event(stem);
        lists.iter().for_each(|list| self.change_list(live, *list, id_name, action, payloads));
    }

    fn change_list(&mut self, live: &mut Live, list: List, id_name: &str, action: &'static str, payloads: &[Value]) {
        let here = match list {
            ServerRoster | RosterApplications => live.ids.name(live.roster_server).to_owned(),
            _ => live.own("currentServerId"),
        };
        let is_of_server = OF_SERVER.contains(&list) || matches!(list, ServerRoster | ChannelRoster | RosterApplications);
        for payload in payloads {
            // Events about a voice group that the user has just left may still arrive.
            let server = [&payload["serverId"], &payload["data"]["serverId"], &payload["data"]["properties"]["serverId"]].into_iter().find_map(Value::as_str);
            let is_elsewhere = list == ChannelRoster && payload["channelId"].as_str().is_some_and(|channel| channel != live.ids.name(live.roster_channel));
            if is_of_server && server.is_some_and(|server| server != here) || is_elsewhere {
                continue;
            }
            let id = payload[id_name].as_str().or(payload["data"].pointer(list.key()).and_then(Value::as_str)).unwrap_or_default().to_owned();
            match list {
                Members => self.note_event(live, &id, action, payload),
                Friends => note_signature(live, &id, &payload["update"]),
                Servers if payload["update"]["properties"]["isFavorite"] == true => self.favorite_added_at = Some(time::now_ms()),
                _ => {}
            }
            live.note(Part::Of(list), action, &id, payload);
            if list == Servers {
                live.note(Part::CurrentServer, action, &id, payload);
            }
            live.change(list, Change { action, id, payload: payload.clone() });
        }
        self.fill(live, list);
        if list == Friends {
            self.fill(live, Activities);
        }
    }

    /// Keeps who came, went or moved, for the list of channel events.
    fn note_event(&mut self, live: &mut Live, id: &str, action: &str, payload: &Value) {
        let old = live.find(Members, id).map(|member| member["currentChannelId"].as_str().unwrap_or_default().to_owned());
        let new = payload["data"]["currentChannelId"].as_str().or(payload["update"]["currentChannelId"].as_str()).unwrap_or_default().to_owned();
        let kind = match (action, &old) {
            ("Add", None) => EventKind::Join,
            ("Update", Some(old)) if !new.is_empty() && new != *old => EventKind::Move,
            ("Remove", Some(_)) => EventKind::Leave,
            _ => return,
        };
        if let Some(member) = live.find(Members, id).or(payload.get("data")).cloned() {
            let user = wire::user(&mut live.ids, &member);
            self.others.retain(|other| other.id != user.id);
            let mut place = |name: &str| Some(live.ids.number(name)).filter(|id| *id != 0);
            let (from, to) = (place(&old.unwrap_or_default()), place(&new));
            self.channel_events.insert(0, ChannelEvent { kind, member: user.id, from, to, at: time::now() });
            self.others.push(user);
        }
    }

    fn update_user(&mut self, live: &mut Live, update: &Value) {
        if let Some(signature) = update["signature"].as_str()
            && !signature.is_empty()
            && live.user["signature"] != signature
        {
            let user = live.user.clone();
            note_activity(live, user, signature);
            self.fill(live, Activities);
        }
        live.note(Part::User, "Update", "", update);
        wire::merge(&mut live.user, update);
        self.fill_user(live);
    }

    fn fill_user(&mut self, live: &mut Live) {
        self.user = wire::user(&mut live.ids, &live.user);
        self.global_permission = wire::level(&live.user["globalPermissionLevel"]);
        let (server, channel) = (live.own("currentServerId"), live.own("currentChannelId"));
        let channel = live.ids.number(&channel);
        if channel != self.channel {
            self.channel_joined_at = time::now();
            self.last_message_at = 0;
        }
        self.server = Some(live.ids.number(&server)).filter(|id| *id != 0);
        self.channel = channel;
        self.fill(live, Channels);
    }

    /// Makes the field for the screens new from what the service sent.
    fn fill(&mut self, live: &mut Live, list: List) {
        let entries = live.lists.get(&list).map_or(&[][..], Vec::as_slice);
        let ids = &mut live.ids;
        match list {
            Friends => self.friends = entries.iter().map(|entry| wire::friend(ids, entry)).collect(),
            FriendGroups => {
                let mut entries: Vec<&Value> = entries.iter().collect();
                entries.sort_by_key(|entry| entry["order"].as_i64());
                self.friend_groups = entries.into_iter().map(|entry| wire::friend_group(ids, entry)).collect();
            }
            FriendApplications => self.friend_applications = entries.iter().map(|entry| wire::application(ids, entry)).collect(),
            MemberApplications => self.member_applications = entries.iter().map(|entry| wire::application(ids, entry)).collect(),
            RosterApplications => self.roster_applications = entries.iter().map(|entry| wire::application(ids, entry)).collect(),
            Activities => {
                self.activities = entries.iter().map(|entry| wire::activity(ids, entry)).collect();
                self.activities.sort_by_key(|activity| std::cmp::Reverse(activity.at));
            }
            Announcements => {
                self.announcements = entries.iter().map(wire::announcement).collect();
                self.announcements.sort_by_key(|announcement| std::cmp::Reverse(announcement.at));
            }
            Notifications => self.notices = entries.iter().map(wire::system_notice).collect(),
            Invitations => {
                self.invitations = entries.iter().map(|entry| wire::invitation(ids, entry)).collect();
                let servers: Vec<Value> = entries.iter().map(|entry| entry["server"].clone()).collect();
                servers.into_iter().filter(|server| live.find(OtherServers, server["serverId"].as_str().unwrap_or_default()).is_none()).collect::<Vec<_>>().into_iter().for_each(|server| live.put(OtherServers, server));
                self.fill_places(live);
            }
            Servers | OtherServers | Channels => self.fill_places(live),
            Members => self.members = entries.iter().map(|entry| wire::member(ids, entry, None)).collect(),
            ServerRoster => self.server_roster = entries.iter().map(|entry| wire::member(ids, entry, None)).collect(),
            ChannelRoster => self.channel_roster = entries.iter().map(|entry| wire::member(ids, entry, Some(live.roster_channel))).collect(),
        }
    }

    /// The voice groups and the channels, which need each other.
    fn fill_places(&mut self, live: &mut Live) {
        let server = live.own("currentServerId");
        let reception = live.find(Servers, &server).and_then(|server| server["receptionLobbyId"].as_str()).unwrap_or_default().to_owned();
        let empty = Vec::new();
        let ids = &mut live.ids;
        let reception = ids.number(&reception);

        self.servers = live.lists.get(&Servers).unwrap_or(&empty).iter().map(|entry| wire::server(ids, entry)).collect();
        for other in live.lists.get(&OtherServers).unwrap_or(&empty) {
            let other = wire::server(ids, other);
            match self.servers.iter_mut().find(|server| server.id == other.id) {
                Some(server) => (server.is_official, server.online) = (other.is_official, other.online),
                None => self.servers.push(other),
            }
        }

        let mut channels: Vec<&Value> = live.lists.get(&Channels).unwrap_or(&empty).iter().collect();
        channels.sort_by_key(|channel| (channel["isLobby"] != true, channel["order"].as_i64()));
        self.channels = channels.into_iter().map(|entry| wire::channel(ids, entry)).collect();
        self.channels.iter_mut().for_each(|channel| channel.is_reception = channel.id == reception);
    }
}

/// The other person of a conversation: who wrote it, or for own messages and notices the other one of the pair.
pub fn partner<'a>(message: &'a Value, me: &str) -> &'a str {
    let id = |value: &'a Value| value.as_str().unwrap_or_default();
    match id(&message["sender"]["userId"]) {
        "" => {}
        sender if sender != me => return sender,
        _ => {}
    }
    if id(&message["userId1"]) == me { id(&message["userId2"]) } else { id(&message["userId1"]) }
}

fn note_signature(live: &mut Live, id: &str, update: &Value) {
    let Some(signature) = update["signature"].as_str().filter(|signature| !signature.is_empty()) else { return };
    let friend = live.find(Friends, id).filter(|friend| friend["properties"]["relationStatus"] == 2 && friend["signature"] != signature).cloned();
    if let Some(friend) = friend {
        note_activity(live, friend, signature);
    }
}

/// A new signature shows as an activity right away; the service gives it an id only in the next list.
fn note_activity(live: &mut Live, user: Value, content: &str) {
    let now = time::now() * 1000;
    let id = format!("new-{}", live.list(Activities).len());
    let activity = json!({ "activityId": id, "content": content, "occurredAt": now, "user": user });
    live.note(Part::Of(Activities), "Add", &id, &activity);
    live.lists.entry(Activities).or_default().push(activity);
}

#[cfg(test)]
pub mod tests {
    use eframe::egui::Context;

    use super::*;
    use crate::net::http::Address;

    /// A session that is connected to nothing and keeps what is sent.
    pub fn session() -> Store {
        let (link, _) = Link::new(Address::parse("http://localhost:1").unwrap(), &Context::default());
        let mut store = Store::for_service(link, Store::default());
        store.set_user(json!({ "userId": "me", "name": "Me", "currentServerId": "s", "currentChannelId": "c1", "globalPermissionLevel": 1 }));
        store.set_list(Servers, json!([{ "serverId": "s", "name": "S", "receptionLobbyId": "c2", "properties": { "serverPermissionLevel": 2 } }]));
        let channel = |id: &str, order: i32, level: i32| json!({ "channelId": id, "order": order, "isLobby": order == 9, "serverId": "s", "properties": { "channelPermissionLevel": level } });
        store.set_list(Channels, json!([channel("c2", 1, 1), channel("c1", 0, 3), channel("c0", 9, 1)]));
        store.set_list(Members, json!([member("me", "c1"), member("a", "c1")]));
        store
    }

    fn member(id: &str, channel: &str) -> Value {
        json!({ "userId": id, "name": id, "currentChannelId": channel, "properties": { "serverId": "s", "nickname": null, "effectivePermissionLevel": 2 } })
    }

    pub fn id(store: &mut Store, name: &str) -> Id {
        store.live.as_mut().unwrap().ids.number(name)
    }

    #[test]
    fn the_place_of_the_user_decides_what_they_may_do() {
        let mut store = session();
        let [c0, c1, away] = ["c0", "c1", "nowhere"].map(|name| id(&mut store, name));
        assert_eq!((store.level(), store.level_in(c1), store.level_in(c0), store.level_in(away)), (2, 3, 2, 2));
        store.receive("userUpdate", &[json!({ "update": { "globalPermissionLevel": 7 } })]);
        assert_eq!((store.level(), store.level_in(c0)), (7, 7));
        let names: Vec<&str> = store.channels.iter().map(|channel| store.live.as_ref().unwrap().ids.name(channel.id)).collect();
        assert_eq!(names, ["c0", "c1", "c2"]);
        assert!(store.channels[2].is_reception);
    }

    #[test]
    fn members_come_move_and_go() {
        let mut store = session();
        store.receive("serverOnlineMemberAdd", &[json!({ "data": member("b", "c1") }), json!({ "data": { "userId": "x", "properties": { "serverId": "other" } } })]);
        assert_eq!(store.members.len(), 3);
        store.receive("serverOnlineMemberUpdate", &[json!({ "userId": "b", "serverId": "s", "update": { "currentChannelId": "c2", "properties": { "nickname": "Bee" } } })]);
        let b = id(&mut store, "b");
        let c2 = id(&mut store, "c2");
        assert_eq!((store.member(b).unwrap().channel, store.member(b).unwrap().display_name()), (Some(c2), "Bee"));
        store.receive("serverOnlineMemberRemove", &[json!({ "userId": "b", "serverId": "s" })]);
        assert!(store.member(b).is_none());
        let kinds: Vec<EventKind> = store.channel_events.iter().map(|event| event.kind).collect();
        assert_eq!(kinds, [EventKind::Leave, EventKind::Move, EventKind::Join]);
        assert_eq!(store.user_by_id(b).unwrap().name, "b", "the events still know who it was");
    }

    #[test]
    fn a_direct_message_belongs_to_the_other_person() {
        let mut store = session();
        let message = |sender: &str| json!({ "type": "dm", "content": "hi", "sentAt": 1000, "userId1": "a", "userId2": "me", "sender": { "userId": sender, "name": sender } });
        store.receive("directMessage", &[message("a"), message("me"), json!({ "type": "warn", "content": "x", "userId1": "a", "userId2": "me" })]);
        let a = id(&mut store, "a");
        assert_eq!(store.direct_messages.iter().map(|(with, _)| *with).collect::<Vec<_>>(), [a; 3]);
    }

    #[test]
    fn leaving_forgets_the_voice_group() {
        let mut store = session();
        store.receive("userUpdate", &[json!({ "update": { "currentServerId": null, "currentChannelId": null } })]);
        store.clear_server();
        assert_eq!((store.server, store.channels.len(), store.members.len(), store.servers.len()), (None, 0, 0, 1));
    }

    #[test]
    fn notices_of_the_system_come_as_a_list() {
        let mut store = session();
        store.set_list(Notifications, json!([{ "notificationId": 1, "content": "old" }, { "notificationId": 2, "content": "new" }]));
        assert_eq!(store.shown_notice().map(|notice| notice.content.as_str()), Some("new"));
        store.closed_notices.insert(2);
        assert_eq!(store.shown_notice().map(|notice| notice.content.as_str()), Some("old"));
        store.closed_notices.insert(1);
        assert!(store.shown_notice().is_none());
    }

    #[test]
    fn what_the_service_found_is_shown_as_it_is() {
        let mut store = session();
        let server = |id: &str, number: &str, special: &str| json!({ "serverId": id, "name": id, "displayId": number, "specialId": special });
        store.set_found("77", json!([server("s", "1", ""), server("a", "5", ""), server("b", "1770", ""), server("c", "3", "77")]));
        let [s, a, b, c] = ["s", "a", "b", "c"].map(|name| id(&mut store, name));
        assert_eq!(store.found, Found { query: "77".into(), exact: Some(c), own: vec![s], others: vec![b, a] });
        store.set_found("77", json!([]));
        assert!(store.found.is_empty());
    }

    #[test]
    fn what_changes_during_a_reading_is_not_lost() {
        let mut store = session();
        let members = Part::Of(Members);
        let question = store.ask_for(members);
        store.receive("serverOnlineMemberAdd", &[json!({ "data": member("b", "c1") })]);
        store.receive("serverOnlineMemberRemove", &[json!({ "userId": "a", "serverId": "s" })]);
        // This was read before both.
        assert!(store.answer(members, question, json!([member("me", "c1"), member("a", "c1")])));
        assert_eq!(store.members.iter().map(|member| member.user.name.as_str()).collect::<Vec<_>>(), ["me", "b"]);
        assert_eq!(store.channel_events.len(), 2, "nobody came or went twice");

        // Only the last answer counts.
        let (old, new) = (store.ask_for(members), store.ask_for(members));
        assert!(store.answer(members, new, json!([member("me", "c1")])));
        assert!(!store.answer(members, old, json!([])));
        assert_eq!(store.members.len(), 1);

        let question = store.ask_for(Part::User);
        store.receive("userUpdate", &[json!({ "update": { "name": "New" } })]);
        assert!(store.answer(Part::User, question, json!({ "userId": "me", "name": "Me", "currentServerId": "s", "currentChannelId": "c1" })));
        assert_eq!(store.user.name, "New");

        // No answer changes nothing, and what comes later does not count twice.
        let question = store.ask_for(Part::CurrentServer);
        store.no_answer(Part::CurrentServer, question);
        let question = store.ask_for(Part::CurrentServer);
        store.receive("serverUpdate", &[json!({ "serverId": "s", "update": { "name": "T" } })]);
        assert!(store.answer(Part::CurrentServer, question, json!({ "serverId": "s", "name": "S" })));
        assert_eq!(store.current_server().name, "T");
    }

    #[test]
    fn a_signature_during_a_reading_shows_once() {
        let mut store = session();
        let activity = |content: &str, at: i64| json!({ "activityId": content, "content": content, "occurredAt": at, "user": { "userId": "me" } });
        let activities = Part::Of(Activities);
        for (answer, expected) in [(json!([activity("old", 1)]), vec!["new", "old"]), (json!([activity("new", 2), activity("old", 1)]), vec!["new", "old"])] {
            store.set_user(json!({ "userId": "me", "signature": "old" }));
            let question = store.ask_for(activities);
            store.receive("userUpdate", &[json!({ "update": { "signature": "new" } })]);
            assert!(store.answer(activities, question, answer));
            assert_eq!(store.activities.iter().map(|activity| activity.content.as_str()).collect::<Vec<_>>(), expected);
        }
    }

    /// A guest is in a voice group that none of their lists has.
    #[test]
    fn the_current_voice_group_stays_when_the_own_ones_are_read() {
        let mut store = session();
        let question = store.ask_for(Part::Of(Servers));
        assert!(store.answer(Part::Of(Servers), question, json!([{ "serverId": "t", "name": "T" }])));
        assert_eq!((store.current_server().name.as_str(), store.servers.len()), ("S", 2));
    }

    #[test]
    fn recommendations_keep_their_order_and_the_newest_announcement_is_the_first() {
        let mut store = session();
        store.set_recommended(json!([{ "serverId": "t", "tags": "", "online": 5 }, { "serverId": "s", "tags": "official", "online": 7 }]));
        let ids = ["t", "s"].map(|name| id(&mut store, name));
        assert_eq!(store.recommended, ids);
        assert!(store.current_server().is_official && store.current_server().online == 7);
        store.set_recommended(json!([{ "serverId": "t", "tags": "" }]));
        assert_eq!(store.recommended, ids[..1]);
        store.set_list(Announcements, json!([{ "announcementId": 1, "publishedAt": 1000 }, { "announcementId": 2, "publishedAt": 5000 }]));
        assert_eq!(store.announcements.iter().map(|announcement| announcement.id).collect::<Vec<_>>(), [2, 1]);
    }

    #[test]
    fn a_new_favorite_is_told_to_the_user() {
        let mut store = session();
        let update = |is_favorite: bool| json!({ "serverId": "s", "update": { "properties": { "isFavorite": is_favorite } } });
        store.receive("serverUpdate", &[update(false)]);
        assert_eq!(store.favorite_added_at, None);
        store.receive("serverUpdate", &[update(true)]);
        assert!(store.favorite_added_at.is_some());
    }

    #[test]
    fn the_queue_is_in_order() {
        let mut store = session();
        store.receive("queueMembersSet", &[json!({ "userId": "me", "position": 1, "isQueueControlled": true }), json!({ "userId": "a", "position": -1 })]);
        let a = id(&mut store, "a");
        assert_eq!((store.queue[0], store.queue[1], store.is_queue_controlled), (a, store.user.id, true));
        store.receive("queueMembersSet", &[json!({ "userId": "me", "position": 0 }), json!({ "userId": "a", "position": -1 })]);
        assert_eq!((store.queue[1], store.queue_direct), (store.user.id, 1));
    }
}
