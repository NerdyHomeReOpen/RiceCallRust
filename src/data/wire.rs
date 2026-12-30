//! Turns the JSON of Main Service (`shared/entities.ts`) into the types of the screens.

use std::collections::HashMap;

use serde_json::Value;

use super::*;
use crate::{i18n, net::http::is_here};

const USER_PICTURE: &str = "default/userAvatar.webp";
const SERVER_PICTURE: &str = "default/serverAvatar.webp";

/// Numbers for the long ids of the service, which are easier to copy and compare. 0 is nothing.
#[derive(Default)]
pub struct Ids {
    numbers: HashMap<String, Id>,
    names: Vec<String>,
}

impl Ids {
    pub fn number(&mut self, name: &str) -> Id {
        if name.is_empty() {
            return 0;
        }
        if let Some(id) = self.numbers.get(name) {
            return *id;
        }
        self.names.push(name.to_owned());
        let id = self.names.len() as Id;
        self.numbers.insert(name.to_owned(), id);
        id
    }

    /// The id as the service knows it.
    pub fn name(&self, id: Id) -> &str {
        (id as usize).checked_sub(1).and_then(|index| self.names.get(index)).map_or("", String::as_str)
    }

    fn of(&mut self, value: &Value) -> Id {
        value.as_str().map_or(0, |name| self.number(name))
    }

    fn maybe(&mut self, value: &Value) -> Option<Id> {
        value.as_str().filter(|name| !name.is_empty()).map(|name| self.number(name))
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn number(value: &Value) -> u32 {
    value.as_f64().unwrap_or(0.0).max(0.0) as u32
}

fn is(value: &Value) -> bool {
    value.as_bool().unwrap_or(false)
}

/// Times come in milliseconds.
pub fn seconds(value: &Value) -> i64 {
    value.as_f64().unwrap_or(0.0) as i64 / 1000
}

/// The end of a block: 0 is none, -1 is for good.
fn block(value: &Value) -> Option<i64> {
    match value.as_f64().unwrap_or(0.0) as i64 {
        0 => None,
        until if until < 0 => Some(-1),
        until => Some(until / 1000),
    }
}

/// The address of a picture. Only those on this computer are read; the others show the default one.
fn picture(value: &Value, default: &str) -> String {
    value.as_str().filter(|url| is_here(url)).unwrap_or(default).to_owned()
}

pub fn level(value: &Value) -> u8 {
    value.as_u64().unwrap_or(1) as u8
}

/// An outer key of an update replaces the old value; `properties` are merged key by key.
pub fn merge(entity: &mut Value, update: &Value) {
    let (Some(entity), Some(update)) = (entity.as_object_mut(), update.as_object()) else { return };
    for (key, value) in update {
        match (key.as_str(), entity.get_mut(key).and_then(Value::as_object_mut), value.as_object()) {
            ("properties", Some(old), Some(new)) => old.extend(new.clone()),
            _ => drop(entity.insert(key.clone(), value.clone())),
        }
    }
}

pub fn user(ids: &mut Ids, value: &Value) -> User {
    let mut badges: Vec<&Value> = value["badges"].as_array().into_iter().flatten().collect();
    badges.sort_by_key(|badge| badge["properties"]["order"].as_i64());
    User {
        id: ids.of(&value["userId"]),
        display_id: text(&value["displayId"]),
        name: text(&value["name"]),
        avatar: picture(&value["avatarUrl"], USER_PICTURE),
        signature: text(&value["signature"]),
        about: text(&value["about"]),
        country: text(&value["country"]),
        level: number(&value["level"]),
        vip: number(&value["vip"]),
        xp: number(&value["xp"]),
        required_xp: number(&value["requiredXp"]),
        birthday: (number(&value["birthYear"]) as i32, number(&value["birthMonth"]), number(&value["birthDay"])),
        status: status(&value["status"]),
        gender: if value["gender"] == "female" { Gender::Female } else { Gender::Male },
        is_verified: is(&value["isVerified"]),
        badges: badges.into_iter().map(badge).collect(),
    }
}

fn badge(value: &Value) -> Badge {
    // The pictures are on the web; the App's own ones are in this program under the same name.
    let file = value["iconUrl"].as_str().unwrap_or_default().rsplit('/').next().unwrap_or_default();
    let own = &value["properties"];
    Badge {
        name: text(&value["name"]),
        description: text(&value["description"]),
        icon: file.to_owned(),
        nickname: text(&own["displayNickname"]),
        shown_until: Some(seconds(&own["showEndsAt"])).filter(|at| *at > 0),
    }
}

fn status(value: &Value) -> Status {
    match value.as_str() {
        Some("online") => Status::Online,
        Some("dnd") => Status::Dnd,
        Some("idle") => Status::Idle,
        Some("gn") => Status::Gn,
        _ => Status::Offline,
    }
}

pub fn status_name(status: Status) -> &'static str {
    match status {
        Status::Online => "online",
        Status::Dnd => "dnd",
        Status::Idle => "idle",
        Status::Gn => "gn",
        Status::Offline => "offline",
    }
}

pub fn friend(ids: &mut Ids, value: &Value) -> Friend {
    let own = &value["properties"];
    Friend {
        user: user(ids, value),
        note: text(&own["note"]),
        relation: match own["relationStatus"].as_i64() {
            Some(2) => Relation::Friend,
            Some(1) => Relation::Pending,
            _ => Relation::Stranger,
        },
        is_blocked: is(&own["isBlocked"]),
        group: ids.maybe(&own["friendGroupId"]),
        server: ids.maybe(&value["currentServerId"]),
    }
}

pub fn friend_group(ids: &mut Ids, value: &Value) -> FriendGroup {
    FriendGroup { id: ids.of(&value["friendGroupId"]), name: text(&value["name"]) }
}

pub fn activity(ids: &mut Ids, value: &Value) -> Activity {
    Activity { user: user(ids, &value["user"]), content: text(&value["content"]), at: seconds(&value["occurredAt"]) }
}

pub fn application(ids: &mut Ids, value: &Value) -> Application {
    Application { sender: user(ids, &value["sender"]), description: text(&value["description"]), at: seconds(&value["sentAt"]) }
}

pub fn invitation(ids: &mut Ids, value: &Value) -> Invitation {
    Invitation { server: ids.of(&value["server"]["serverId"]), description: text(&value["description"]), at: seconds(&value["sentAt"]) }
}

pub fn announcement(value: &Value) -> Announcement {
    Announcement {
        id: value["announcementId"].as_i64().unwrap_or_default(),
        title: text(&value["title"]),
        image: picture(&value["attachmentUrl"], ""),
        content: text(&value["content"]),
        category: text(&value["category"]),
        at: seconds(&value["publishedAt"]),
    }
}

pub fn system_notice(value: &Value) -> Notice {
    Notice { id: value["notificationId"].as_i64().unwrap_or_default(), content: text(&value["content"]) }
}

pub fn server(ids: &mut Ids, value: &Value) -> Server {
    let own = &value["properties"];
    let tags = value["tags"].as_str().unwrap_or_default();
    Server {
        id: ids.of(&value["serverId"]),
        name: text(&value["name"]),
        avatar: picture(&value["avatarUrl"], SERVER_PICTURE),
        announcement: text(&value["announcement"]),
        apply_notice: text(&value["applyNotice"]),
        description: text(&value["description"]),
        display_id: value["specialId"].as_str().filter(|id| !id.is_empty()).map_or_else(|| text(&value["displayId"]), str::to_owned),
        slogan: text(&value["slogan"]),
        level: number(&value["level"]),
        wealth: number(&value["wealth"]),
        receive_apply: is(&value["receiveApply"]),
        is_verified: is(&value["isVerified"]),
        kind: match value["type"].as_str() {
            Some("game") => ServerKind::Game,
            Some("entertainment") => ServerKind::Entertainment,
            _ => ServerKind::Other,
        },
        visibility: match value["visibility"].as_str() {
            Some("private") => "private",
            Some("invisible") => "invisible",
            Some("blocked") => "blocked",
            _ => "public",
        },
        founded_at: seconds(&value["foundedAt"]),
        online: number(&value["online"]),
        has_show: is(&value["isShowAvailable"]),
        is_official: tags.split(',').any(|tag| tag.trim() == "official"),
        is_owned: is(&own["isOwned"]),
        is_recent: is(&own["isRecent"]),
        last_visit: own["lastConnectedAt"].as_f64().unwrap_or(0.0) as i64,
        is_favorite: is(&own["isFavorite"]),
        permission: level(&own["serverPermissionLevel"]),
        contribution: number(&own["contribution"]),
    }
}

pub fn channel(ids: &mut Ids, value: &Value) -> Channel {
    Channel {
        id: ids.of(&value["channelId"]),
        name: text(&value["name"]),
        announcement: text(&value["announcement"]),
        is_category: value["type"] == "category",
        category: ids.maybe(&value["categoryId"]),
        order: number(&value["order"]),
        is_lobby: is(&value["isLobby"]),
        is_reception: false,
        permission: level(&value["properties"]["channelPermissionLevel"]),
        visibility: match value["visibility"].as_str() {
            Some("member") => Visibility::Member,
            Some("private") => Visibility::Private,
            Some("readonly") => Visibility::Readonly,
            _ => Visibility::Public,
        },
        voice_mode: match value["voiceMode"].as_str() {
            Some("admin") => VoiceMode::Admin,
            Some("queue") => VoiceMode::Queue,
            _ => VoiceMode::Free,
        },
        password: text(&value["password"]),
        user_limit: number(&value["userLimit"]),
        bitrate: number(&value["bitrate"]),
        queue_seconds: number(&value["queueSeconds"]),
        guest_text_gap: number(&value["guestTextGapSeconds"]),
        guest_text_wait: number(&value["guestTextWaitSeconds"]),
        guest_text_max: number(&value["guestTextMaxLength"]),
        forbid_text: is(&value["forbidText"]),
        forbid_queue: is(&value["forbidQueue"]),
        forbid_guest_text: is(&value["forbidGuestText"]),
        forbid_guest_voice: is(&value["forbidGuestVoice"]),
        forbid_guest_queue: is(&value["forbidGuestQueue"]),
        forbid_guest_url: is(&value["forbidGuestUrl"]),
    }
}

/// A member who is online, or one of the list of all members.
pub fn member(ids: &mut Ids, value: &Value, channel: Option<Id>) -> Member {
    let own = &value["properties"];
    let highest = ["effectivePermissionLevel", "channelPermissionLevel", "serverPermissionLevel"].iter().map(|name| level(&own[*name])).max().unwrap_or(1);
    Member {
        user: user(ids, value),
        nickname: own["nickname"].as_str().filter(|name| !name.is_empty()).map(str::to_owned),
        permission: if channel.is_some() { level(&own["channelPermissionLevel"]) } else { highest },
        highest,
        contribution: number(&own["contribution"]),
        joined_at: seconds(&own["joinedAt"]),
        channel: ids.maybe(&value["currentChannelId"]),
        entered_at: own["lastJoinChannelAt"].as_f64().unwrap_or(0.0) as i64,
        is_text_muted: is(&own["isTextMuted"]),
        is_voice_muted: is(&own["isVoiceMuted"]),
        is_speaking: false,
        blocked_until: block(&own["serverBlockedUntil"]),
        channel_block: channel.zip(block(&own["channelBlockedUntil"])),
    }
}

/// A message of a person, or a notice of the service with the words of `parameter` in it.
pub fn message(ids: &mut Ids, value: &Value) -> Message {
    let kind = match value["type"].as_str() {
        Some("info") => MessageKind::Info,
        Some("warn") => MessageKind::Warn,
        Some("event") => MessageKind::Event,
        Some("alert") => MessageKind::Alert,
        _ => MessageKind::General,
    };
    let sender = value["sender"].is_object().then(|| sender(ids, &value["sender"]));
    // Notices may name any text, people only these.
    let is_key = |word: &str| if sender.is_none() { word.starts_with("message:") } else { ["guest-send-an-external-link", "message:send-shake-window", "message:receive-shake-window"].contains(&word) };
    let words = value["content"].as_str().unwrap_or_default().split(' ');
    let content = words.map(|word| if is_key(word) { notice(word, &value["parameter"], true) } else { word.to_owned() }).collect::<Vec<_>>().join(" ");
    Message { kind, sender, content, at: seconds(&value["sentAt"]), about: ids.maybe(&value["contentMetadata"]["userId"]) }
}

fn sender(ids: &mut Ids, value: &Value) -> Sender {
    let own = &value["properties"];
    Sender {
        id: ids.of(&value["userId"]),
        name: own["nickname"].as_str().filter(|name| !name.is_empty()).map_or_else(|| text(&value["name"]), str::to_owned),
        gender: if value["gender"] == "female" { Gender::Female } else { Gender::Male },
        permission: level(&own["effectivePermissionLevel"]),
        vip: number(&value["vip"]),
    }
}

/// The text of a key with its parameters. `is_markup` is for places that read HTML: the words must not become tags there.
pub fn notice(key: &str, parameter: &Value, is_markup: bool) -> String {
    let mut words: Vec<(String, String)> = parameter
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, value)| (name.clone(), value.as_str().map_or_else(|| if value.is_null() { String::new() } else { value.to_string() }, str::to_owned)))
        .collect();
    if let Some(level) = parameter["userPermissionLevel"].as_u64() {
        words.push(("permissionText".to_owned(), i18n::t(permission::key(level as u8))));
    }
    if is_markup {
        words.iter_mut().for_each(|(_, word)| *word = crate::text::html::escape(word));
    }
    i18n::named(key, &words)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn updates_replace_the_outside_and_merge_the_properties() {
        let mut entity = json!({ "name": "a", "badges": [1, 2], "properties": { "note": "x", "isBlocked": false } });
        merge(&mut entity, &json!({ "badges": [3], "properties": { "isBlocked": true } }));
        assert_eq!(entity, json!({ "name": "a", "badges": [3], "properties": { "note": "x", "isBlocked": true } }));
    }

    #[test]
    fn a_badge_says_for_whom_and_until_when() {
        let of = |ends: i64| badge(&json!({ "name": "a", "properties": { "displayNickname": "Rice", "showEndsAt": ends } }));
        assert_eq!((of(1_798_229_119_545).shown_until, of(0).shown_until, of(-1).shown_until), (Some(1_798_229_119), None, None));
        assert_eq!(of(0).nickname, "Rice");
    }

    #[test]
    fn times_and_blocks_are_in_seconds() {
        assert_eq!(seconds(&json!(1_798_229_119_545_i64)), 1_798_229_119);
        assert_eq!((block(&json!(0)), block(&json!(-1)), block(&json!(5000)), block(&Value::Null)), (None, Some(-1), Some(5), None));
    }

    #[test]
    fn notices_get_their_words_without_tags() {
        let value = json!({ "type": "event", "content": "message:forbid-user-text-in-channel", "parameter": { "target": "<b>A</b>", "operator": "B" }, "sentAt": 1000 });
        let message = message(&mut Ids::default(), &value);
        assert_eq!((message.kind, message.at), (MessageKind::Event, 1));
        assert!(message.content.contains("&lt;b") && message.content.contains("【B】") && !message.content.contains("{{"), "{}", message.content);
    }

    #[test]
    fn people_cannot_write_notices() {
        let say = |content: &str| message(&mut Ids::default(), &json!({ "type": "dm", "content": content, "sender": { "userId": "a" } })).content;
        assert_eq!(say("a message:blocked-by-server b"), "a message:blocked-by-server b");
        assert_ne!(say("message:receive-shake-window"), "message:receive-shake-window");
    }

    #[test]
    fn an_id_keeps_its_number() {
        let mut ids = Ids::default();
        let (a, b) = (ids.number("a"), ids.number("b"));
        assert_eq!((ids.number("a"), ids.number("")), (a, 0));
        assert_eq!((ids.name(b), ids.name(0)), ("b", ""));
    }
}
