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
    /// All members, for the settings of the voice group.
    ServerRoster,
    /// The same with what they may do in one channel.
    ChannelRoster,
}

use List::*;

/// The lists that end when the user leaves the voice group.
const OF_SERVER: [List; 5] = [Channels, Members, MemberApplications, ServerRoster, ChannelRoster];

impl List {
    /// Where an entry says which one it is.
    fn key(self) -> &'static str {
        match self {
            Friends | Members | ServerRoster | ChannelRoster => "/userId",
            FriendApplications | MemberApplications => "/sender/userId",
            FriendGroups => "/friendGroupId",
            Activities => "/activityId",
            Servers | OtherServers => "/serverId",
            Invitations => "/server/serverId",
            Announcements => "/announcementId",
            Notifications => "/notificationId",
            Channels => "/channelId",
        }
    }

    /// The list and the name of the id for the events `<stem>Add`, `<stem>Update` and `<stem>Remove`.
    fn of_event(stem: &str) -> Option<(Self, &'static str)> {
        Some(match stem {
            "friend" => (Friends, "targetId"),
            "friendGroup" => (FriendGroups, "friendGroupId"),
            "friendApplication" => (FriendApplications, "senderId"),
            "server" => (Servers, "serverId"),
            "serverMember" => (ServerRoster, "userId"),
            "serverOnlineMember" => (Members, "userId"),
            "serverMemberApplication" => (MemberApplications, "userId"),
            "channel" => (Channels, "channelId"),
            "channelMember" => (ChannelRoster, "userId"),
            "memberInvitation" => (Invitations, "serverId"),
            _ => return None,
        })
    }
}

pub struct Live {
    pub link: Link,
    pub ids: Ids,
    user: Value,
    lists: HashMap<List, Vec<Value>>,
    /// The channel that [`List::ChannelRoster`] is about.
    pub roster_channel: Id,
}

impl Live {
    pub fn new(link: Link) -> Self {
        Self { link, ids: Ids::default(), user: Value::Null, lists: HashMap::new(), roster_channel: 0 }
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

    pub fn set_user(&mut self, user: Value) {
        self.with_live(|store, live| {
            live.user = user;
            store.fill_user(live);
        });
    }

    pub fn set_list(&mut self, list: List, entries: Value) {
        if let Value::Array(entries) = entries {
            self.with_live(|store, live| {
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

    /// Keeps the answer to a search.
    pub fn set_found(&mut self, entries: Value) {
        let names: Vec<String> = entries.as_array().into_iter().flatten().filter_map(|entry| entry["serverId"].as_str()).map(str::to_owned).collect();
        self.put_all(OtherServers, entries);
        self.with_live(|store, live| store.found = names.iter().map(|name| live.ids.number(name)).collect());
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
            for list in OF_SERVER {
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
        let Some((list, id_name)) = List::of_event(stem) else { return };
        let here = live.own("currentServerId");
        for payload in payloads {
            // Events about a voice group that the user has just left may still arrive.
            let server = [&payload["serverId"], &payload["data"]["serverId"], &payload["data"]["properties"]["serverId"]].into_iter().find_map(Value::as_str);
            if OF_SERVER.contains(&list) && server.is_some_and(|server| server != here) {
                continue;
            }
            let id = payload[id_name].as_str().or(payload["data"].pointer(list.key()).and_then(Value::as_str)).unwrap_or_default().to_owned();
            match list {
                Members => self.note_event(live, &id, action, payload),
                Friends => note_signature(live, &id, &payload["update"]),
                Servers if payload["update"]["properties"]["isFavorite"] == true => self.favorite_added_at = Some(time::now_ms()),
                _ => {}
            }
            match action {
                "Add" => live.put(list, payload["data"].clone()),
                "Remove" => live.lists.entry(list).or_default().retain(|entry| entry.pointer(list.key()).is_none_or(|key| *key != id)),
                _ => {
                    let entries = live.lists.entry(list).or_default();
                    entries.iter_mut().filter(|entry| entry.pointer(list.key()).is_some_and(|key| *key == id)).for_each(|entry| wire::merge(entry, &payload["update"]));
                }
            }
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
        wire::merge(&mut live.user, update);
        self.fill_user(live);
    }

    fn fill_user(&mut self, live: &mut Live) {
        self.user = wire::user(&mut live.ids, &live.user);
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
            Activities => {
                self.activities = entries.iter().map(|entry| wire::activity(ids, entry)).collect();
                self.activities.sort_by_key(|activity| std::cmp::Reverse(activity.at));
            }
            Announcements => self.announcements = entries.iter().map(wire::announcement).collect(),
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
        let (server, channel) = (live.own("currentServerId"), live.own("currentChannelId"));
        let level = |value: Option<&Value>, name: &str| value.map_or(0, |value| wire::level(&value["properties"][name]));
        let own = level(live.find(Channels, &channel), "channelPermissionLevel").max(wire::level(&live.user["globalPermissionLevel"]));
        let reception = live.find(Servers, &server).and_then(|server| server["receptionLobbyId"].as_str()).unwrap_or_default().to_owned();
        let empty = Vec::new();
        let ids = &mut live.ids;
        let reception = ids.number(&reception);

        self.servers = live.lists.get(&Servers).unwrap_or(&empty).iter().map(|entry| wire::server(ids, entry)).collect();
        if let Some(server) = self.servers.iter_mut().find(|server| Some(server.id) == self.server) {
            server.permission = server.permission.max(own);
        }
        for other in live.lists.get(&OtherServers).unwrap_or(&empty) {
            let other = wire::server(ids, other);
            match self.servers.iter_mut().find(|server| server.id == other.id) {
                Some(server) => (server.is_recommended, server.is_official, server.online) = (other.is_recommended, other.is_official, other.online),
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
    live.lists.entry(Activities).or_default().push(json!({ "activityId": id, "content": content, "occurredAt": now, "user": user }));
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
        let store = session();
        assert_eq!(store.current_server().permission, 3);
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
        store.set_found(json!([{ "serverId": "s", "name": "S" }, { "serverId": "t", "name": "T" }]));
        let names = |found: Vec<&Server>| found.iter().map(|server| server.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(store.found_servers("no name has this")), ["S", "T"]);
        store.set_found(json!([]));
        assert!(store.found_servers("s").is_empty());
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
