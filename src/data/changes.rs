//! What a user can change. With a service each change is a request, whose effect comes back as an event;
//! without one it applies to the made-up data right away.

use serde_json::{Map, Value, json};

use super::{live::Live, *};

/// Keeps the names whose value is not the same as before.
fn changed(fields: Vec<(&str, Value, Value)>) -> Value {
    Value::Object(fields.into_iter().filter(|(_, old, new)| old != new).map(|(name, _, new)| (name.to_owned(), new)).collect::<Map<_, _>>())
}

fn is_empty(update: &Value) -> bool {
    update.as_object().is_none_or(Map::is_empty)
}

/// A picture the user chose has no address yet. It is sent on its own.
fn is_own_picture(name: &str) -> bool {
    name.starts_with(crate::assets::OWN_PREFIX)
}

impl Visibility {
    fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Member => "member",
            Self::Private => "private",
            Self::Readonly => "readonly",
        }
    }
}

impl VoiceMode {
    fn name(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Admin => "admin",
            Self::Queue => "queue",
        }
    }
}

/// Times go to the service in milliseconds; -1 is for good.
fn until_ms(until: i64) -> i64 {
    if until < 0 { -1 } else { until * 1000 }
}

impl Store {
    /// Sends `event` when there is a service. `payloads` get the session to look up ids.
    fn send(&self, event: &'static str, payloads: impl FnOnce(&Live) -> Vec<Value>) -> bool {
        let Some(live) = &self.live else { return false };
        live.link.emit(event, payloads(live));
        true
    }

    /// The same for a request about the current voice group.
    fn send_here(&self, event: &'static str, payload: impl FnOnce(&Live) -> Value) -> bool {
        let server = self.server.unwrap_or(0);
        self.send(event, |live| {
            let mut payload = payload(live);
            payload["serverId"] = live.ids.name(server).into();
            vec![payload]
        })
    }

    /// The same for a request about the current channel, and `user` if it is not 0.
    fn send_to_queue(&self, event: &'static str, user: Id, position: Option<i64>) -> bool {
        self.send_here(event, |live| {
            let mut payload = json!({ "channelId": live.ids.name(self.channel) });
            if user != 0 {
                payload["userId"] = live.ids.name(user).into();
            }
            if let Some(position) = position {
                payload["position"] = position.into();
            }
            payload
        })
    }

    // The signed-in user

    /// Changes the signed-in user wherever they are shown.
    pub fn edit_user(&mut self, user: User) {
        let old = &self.user;
        let gender = |user: &User| json!(user.gender.key());
        let mut fields = vec![
            ("name", json!(old.name), json!(user.name)),
            ("signature", json!(old.signature), json!(user.signature)),
            ("about", json!(old.about), json!(user.about)),
            ("country", json!(old.country), json!(user.country)),
            ("birthYear", json!(old.birthday.0), json!(user.birthday.0)),
            ("birthMonth", json!(old.birthday.1), json!(user.birthday.1)),
            ("birthDay", json!(old.birthday.2), json!(user.birthday.2)),
            ("gender", gender(old), gender(&user)),
            ("status", json!(wire::status_name(old.status)), json!(wire::status_name(user.status))),
        ];
        let picture = Some(user.avatar.clone()).filter(|avatar| *avatar != old.avatar && is_own_picture(avatar));
        let update = changed(std::mem::take(&mut fields));
        if self.is_live() {
            if !is_empty(&update) {
                self.send("editUser", |_| vec![json!({ "update": update })]);
            }
            if let Some(picture) = picture {
                self.upload(picture, "user", user.id, |store, update| {
                    store.send("editUser", |_| vec![json!({ "update": update })]);
                });
            }
            return;
        }
        if let Some(member) = self.member_mut(user.id) {
            member.user = user.clone();
        }
        self.user = user;
    }

    pub fn set_status(&mut self, status: Status) {
        if status != self.user.status {
            self.edit_user(User { status, ..self.user.clone() });
        }
    }

    // Friends

    pub fn create_friend_group(&mut self, name: String) {
        if !self.send("createFriendGroup", |_| vec![json!({ "preset": { "name": name } })]) {
            let id = self.next_id();
            self.friend_groups.push(FriendGroup { id, name });
        }
    }

    pub fn rename_friend_group(&mut self, id: Id, name: String) {
        if !self.send("editFriendGroup", |live| vec![json!({ "friendGroupId": live.ids.name(id), "update": { "name": name } })])
            && let Some(group) = self.friend_groups.iter_mut().find(|group| group.id == id)
        {
            group.name = name;
        }
    }

    pub fn delete_friend_group(&mut self, id: Id) {
        if !self.send("deleteFriendGroup", |live| vec![json!({ "friendGroupId": live.ids.name(id) })]) {
            self.friend_groups.retain(|group| group.id != id);
            for friend in self.friends.iter_mut().filter(|friend| friend.group == Some(id)) {
                friend.group = None;
            }
        }
    }

    fn edit_friend(&mut self, id: Id, update: impl FnOnce(&Live) -> Value, change: impl FnOnce(&mut Friend)) {
        if !self.send("editFriend", |live| vec![json!({ "targetId": live.ids.name(id), "update": update(live) })])
            && let Some(friend) = self.friend_mut(id)
        {
            change(friend);
        }
    }

    pub fn note_friend(&mut self, id: Id, note: String) {
        let text = note.clone();
        self.edit_friend(id, |_| json!({ "note": text }), |friend| friend.note = note);
    }

    pub fn move_friend(&mut self, id: Id, group: Option<Id>) {
        self.edit_friend(id, |live| json!({ "friendGroupId": group.map(|group| live.ids.name(group)) }), |friend| friend.group = group);
    }

    pub fn block_user(&mut self, id: Id, is_blocked: bool) {
        if !self.send(if is_blocked { "blockUser" } else { "unblockUser" }, |live| vec![json!({ "targetId": live.ids.name(id) })])
            && let Some(friend) = self.friend_mut(id)
        {
            friend.is_blocked = is_blocked;
        }
    }

    pub fn delete_friend(&mut self, id: Id) {
        if !self.send("deleteFriend", |live| vec![json!({ "targetId": live.ids.name(id) })]) {
            self.friends.retain(|friend| friend.user.id != id);
        }
    }

    /// Takes back an application that waits for an answer.
    pub fn delete_friend_application(&mut self, id: Id) {
        if !self.send("deleteFriendApplication", |live| vec![json!({ "receiverId": live.ids.name(id) })]) {
            self.friends.retain(|friend| friend.user.id != id);
        }
    }

    /// Whether the user already wants to be a friend of this one.
    pub fn has_asked(&self, id: Id) -> bool {
        self.asked.contains_key(&id) || self.friend(id).is_some_and(|friend| friend.relation == Relation::Pending)
    }

    pub fn apply_friend(&mut self, id: Id, description: &str, group: Option<Id>) {
        let is_sent = self.has_asked(id);
        self.asked.insert(id, description.to_owned());
        let is_live = if is_sent {
            self.send("editFriendApplication", |live| vec![json!({ "receiverId": live.ids.name(id), "update": { "description": description } })])
        } else {
            self.send("sendFriendApplication", |live| {
                vec![json!({ "receiverId": live.ids.name(id), "preset": { "description": description }, "friendGroupId": group.map(|group| live.ids.name(group)) })]
            })
        };
        if is_live {
            return;
        }
        if self.friend(id).is_none()
            && let Some(user) = self.user_by_id(id).cloned()
        {
            self.friends.push(Friend { user, note: String::new(), group, relation: Relation::Pending, is_blocked: false, server: None });
        } else if let Some(friend) = self.friend_mut(id) {
            friend.relation = Relation::Pending;
        }
    }

    pub fn approve_friend(&mut self, id: Id, group: Option<Id>, note: String) {
        if self.send("approveFriendApplication", |live| vec![json!({ "senderId": live.ids.name(id), "friendGroupId": group.map(|group| live.ids.name(group)), "note": note })]) {
            return;
        }
        let Some(index) = self.friend_applications.iter().position(|application| application.sender.id == id) else { return };
        let user = self.friend_applications.remove(index).sender;
        self.friends.retain(|friend| friend.user.id != id);
        self.friends.push(Friend { user, note, group, relation: Relation::Friend, is_blocked: false, server: None });
    }

    pub fn reject_friends(&mut self, senders: &[Id]) {
        if !self.send("rejectFriendApplication", |live| senders.iter().map(|id| json!({ "senderId": live.ids.name(*id) })).collect()) {
            self.friend_applications.retain(|application| !senders.contains(&application.sender.id));
        }
    }

    /// Shakes the window of a friend, which leaves a line in the conversation.
    pub fn shake(&mut self, id: Id) {
        if !self.send("shakeWindow", |live| vec![json!({ "targetId": live.ids.name(id) })]) {
            let content = crate::i18n::t("message:send-shake-window");
            self.direct_messages.push((id, Message { kind: MessageKind::Event, sender: None, content, at: time::now(), about: None }));
        }
    }

    /// Main Service keeps a list of the people with whom the user talks without being their friend.
    pub fn mark_stranger(&mut self, id: Id) {
        if !self.is_friend(id) && id != self.user.id {
            self.send("markStranger", |live| vec![json!({ "targetId": live.ids.name(id) })]);
        }
    }

    pub fn send_direct_message(&mut self, to: Id, content: &str) {
        let content = content.trim();
        if content.is_empty() || self.send("sendDirectMessage", |live| vec![json!({ "targetId": live.ids.name(to), "preset": { "type": "dm", "content": content } })]) {
            return;
        }
        let message = Message { kind: MessageKind::General, sender: Some(self.sender()), content: content.to_owned(), at: time::now(), about: None };
        self.direct_messages.push((to, message));
    }

    // Voice groups

    pub fn toggle_favorite(&mut self, id: Id) {
        if !self.send("favoriteServer", |live| vec![json!({ "serverId": live.ids.name(id) })])
            && let Some(server) = self.servers.iter_mut().find(|server| server.id == id)
        {
            server.is_favorite = !server.is_favorite;
            self.favorite_added_at = server.is_favorite.then(crate::data::time::now_ms);
        }
    }

    pub fn join_server(&mut self, id: Id) {
        if self.send("connectServer", |live| vec![json!({ "serverId": live.ids.name(id) })]) {
            return;
        }
        self.server = Some(id);
        self.channel_joined_at = time::now();
        self.last_message_at = 0;
        if let Some(server) = self.servers.iter_mut().find(|server| server.id == id) {
            server.is_recent = true;
        }
    }

    pub fn leave_server(&mut self) {
        if !self.send_here("disconnectServer", |_| json!({})) {
            self.server = None;
        }
    }

    pub fn create_server(&mut self, name: String, slogan: String, kind: ServerKind, avatar: String) {
        if self.is_live() {
            let preset = json!({ "name": name, "slogan": slogan, "type": kind.key() });
            let create = move |store: &mut Self, picture: Value| {
                let mut preset = preset;
                wire::merge(&mut preset, &picture);
                store.send("createServer", |_| vec![json!({ "preset": preset })]);
            };
            if is_own_picture(&avatar) { self.upload(avatar, "server", 0, create) } else { create(self, json!({})) }
            return;
        }
        let id = self.next_id();
        self.servers.push(Server {
            id,
            name,
            slogan,
            kind,
            avatar,
            display_id: (10_000 + id).to_string(),
            level: 1,
            visibility: "public",
            receive_apply: true,
            founded_at: time::now(),
            is_owned: true,
            permission: permission::SERVER_OWNER,
            ..Default::default()
        });
    }

    pub fn edit_server(&mut self, server: Server) {
        let id = server.id;
        let Some(old) = self.servers.iter_mut().find(|old| old.id == id) else { return };
        let update = changed(vec![
            ("name", json!(old.name), json!(server.name)),
            ("slogan", json!(old.slogan), json!(server.slogan)),
            ("description", json!(old.description), json!(server.description)),
            ("announcement", json!(old.announcement), json!(server.announcement)),
            ("applyNotice", json!(old.apply_notice), json!(server.apply_notice)),
            ("receiveApply", json!(old.receive_apply), json!(server.receive_apply)),
            ("type", json!(old.kind.key()), json!(server.kind.key())),
            ("visibility", json!(old.visibility), json!(server.visibility)),
        ]);
        if self.live.is_none() {
            *old = server;
            return;
        }
        let picture = Some(server.avatar).filter(|avatar| *avatar != old.avatar && is_own_picture(avatar));
        let send = move |store: &mut Self, update: Value| {
            if !is_empty(&update) {
                store.send("editServer", |live| vec![json!({ "serverId": live.ids.name(id), "update": update })]);
            }
        };
        send(self, update);
        if let Some(picture) = picture {
            self.upload(picture, "server", id, send);
        }
    }

    /// Sends the picture of a user or voice group; `then` gets the fields that name it. 0 is a voice group that is not made yet.
    fn upload(&self, picture: String, folder: &'static str, of: Id, then: impl FnOnce(&mut Self, Value) + Send + 'static) {
        let (Some(live), Some(pixels)) = (&self.live, crate::assets::pixels(&picture)) else { return };
        let name = if of == 0 { time::now().to_string() } else { live.ids.name(of).to_owned() };
        live.link.run(
            move |service| service.upload(folder, &name, &crate::assets::png(&pixels)),
            move |app, answer| match answer {
                Ok(data) => then(&mut app.store, json!({ "avatar": data["imageName"], "avatarUrl": data["imageUrl"] })),
                Err(failure) => app.show_failure(&failure),
            },
        );
    }

    // Channels

    pub fn edit_channel(&mut self, channel: Channel) {
        let id = channel.id;
        let Some(old) = self.channels.iter_mut().find(|old| old.id == id) else { return };
        if self.live.is_none() {
            *old = channel;
            return;
        }
        let update = changed(vec![
            ("name", json!(old.name), json!(channel.name)),
            ("announcement", json!(old.announcement), json!(channel.announcement)),
            ("password", json!(old.password), json!(channel.password)),
            ("userLimit", json!(old.user_limit), json!(channel.user_limit)),
            ("bitrate", json!(old.bitrate), json!(channel.bitrate)),
            ("queueSeconds", json!(old.queue_seconds), json!(channel.queue_seconds)),
            ("guestTextGapSeconds", json!(old.guest_text_gap), json!(channel.guest_text_gap)),
            ("guestTextWaitSeconds", json!(old.guest_text_wait), json!(channel.guest_text_wait)),
            ("guestTextMaxLength", json!(old.guest_text_max), json!(channel.guest_text_max)),
            ("forbidText", json!(old.forbid_text), json!(channel.forbid_text)),
            ("forbidQueue", json!(old.forbid_queue), json!(channel.forbid_queue)),
            ("forbidGuestText", json!(old.forbid_guest_text), json!(channel.forbid_guest_text)),
            ("forbidGuestVoice", json!(old.forbid_guest_voice), json!(channel.forbid_guest_voice)),
            ("forbidGuestQueue", json!(old.forbid_guest_queue), json!(channel.forbid_guest_queue)),
            ("forbidGuestUrl", json!(old.forbid_guest_url), json!(channel.forbid_guest_url)),
            ("visibility", json!(old.visibility.name()), json!(channel.visibility.name())),
            ("voiceMode", json!(old.voice_mode.name()), json!(channel.voice_mode.name())),
        ]);
        if !is_empty(&update) {
            self.send_here("editChannel", |live| json!({ "channelId": live.ids.name(id), "update": update }));
        }
    }

    /// Changes some of what a channel is.
    pub fn change_channel(&mut self, id: Id, change: impl FnOnce(&mut Channel)) {
        if let Some(mut channel) = self.channel_by_id(id).cloned() {
            change(&mut channel);
            self.edit_channel(channel);
        }
    }

    /// New members come into this channel.
    pub fn set_reception(&mut self, id: Id) {
        if !self.send_here("editServer", |live| json!({ "update": { "receptionLobbyId": live.ids.name(id) } })) {
            self.channels.iter_mut().for_each(|channel| channel.is_reception = channel.id == id);
        }
    }

    /// Puts the channels in the order of `ids`.
    pub fn order_channels(&mut self, ids: &[Id]) {
        let server = self.server.unwrap_or(0);
        // The service counts the channels on each level from 0, without the lobby.
        let place = |channel: &Channel| {
            let siblings = ids.iter().filter(|id| self.channel_by_id(**id).is_some_and(|other| other.category == channel.category && !other.is_lobby));
            siblings.into_iter().position(|id| *id == channel.id)
        };
        let is_live = self.send("editChannel", |live| {
            let channels = self.channels.iter().filter(|channel| !channel.is_lobby);
            channels.filter_map(|channel| Some(json!({ "serverId": live.ids.name(server), "channelId": live.ids.name(channel.id), "update": { "order": place(channel)? } }))).collect()
        });
        if !is_live {
            let places: Vec<Option<usize>> = self.channels.iter().map(place).collect();
            for (channel, place) in self.channels.iter_mut().zip(places) {
                channel.order = place.unwrap_or(0) as u32;
            }
            self.channels.sort_by_key(|channel| ids.iter().position(|id| *id == channel.id).unwrap_or(usize::MAX));
        }
    }

    pub fn create_channel(&mut self, name: String, category: Option<Id>) {
        if self.send_here("createChannel", |live| json!({ "preset": { "name": name, "categoryId": category.map(|id| live.ids.name(id)) } })) {
            return;
        }
        let id = self.next_id();
        if let Some(parent) = self.channels.iter_mut().find(|channel| Some(channel.id) == category) {
            parent.is_category = true;
        }
        let order = self.channels.iter().filter(|channel| channel.category == category && !channel.is_lobby).map(|channel| channel.order + 1).max().unwrap_or(0);
        self.channels.push(Channel { id, name, category, order, ..Default::default() });
    }

    /// Everybody inside goes to the lobby.
    pub fn delete_channel(&mut self, id: Id) {
        if self.send_here("deleteChannel", |live| json!({ "channelId": live.ids.name(id) })) {
            return;
        }
        let lobby = self.channels.iter().find(|channel| channel.is_lobby).map_or(0, |channel| channel.id);
        let is_gone = |channel: &Channel| channel.id == id || channel.category == Some(id);
        let gone: Vec<Id> = self.channels.iter().filter(|channel| is_gone(channel)).map(|channel| channel.id).collect();
        let inside: Vec<Id> = self.members.iter().filter(|member| member.channel.is_some_and(|id| gone.contains(&id))).map(|member| member.user.id).collect();
        for user in inside {
            self.move_member(user, lobby);
        }
        self.channels.retain(|channel| !gone.contains(&channel.id));
    }

    /// The user goes into a channel; private ones want a password.
    pub fn enter_channel(&mut self, id: Id, password: Option<&str>) {
        let is_live = self.send_here("connectChannel", |live| {
            let mut payload = json!({ "channelId": live.ids.name(id) });
            if let Some(password) = password {
                payload["password"] = password.into();
            }
            payload
        });
        if !is_live {
            self.move_member(self.user.id, id);
        }
    }

    pub fn move_member(&mut self, user: Id, to: Id) {
        if user != self.user.id && self.send_here("moveUserToChannel", |live| json!({ "userId": live.ids.name(user), "channelId": live.ids.name(to) })) {
            return;
        }
        let from = self.member(user).and_then(|member| member.channel);
        if from == Some(to) || self.channel_by_id(to).is_none_or(|channel| channel.visibility == Visibility::Readonly) {
            return;
        }
        let last = self.members.iter().map(|member| member.entered_at).max().unwrap_or(0);
        if let Some(member) = self.member_mut(user) {
            member.channel = Some(to);
            member.entered_at = (last + 1).max(time::now() * 1000);
        }
        if user == self.user.id {
            self.channel = to;
            self.channel_joined_at = time::now();
            self.last_message_at = 0;
            self.queue.retain(|id| *id != user);
        }
        if let Some(member) = self.member(user).cloned() {
            self.channel_events.insert(0, ChannelEvent { kind: EventKind::Move, member, from, to: Some(to), at: time::now() });
        }
    }

    pub fn move_members(&mut self, users: &[Id], to: Id) {
        let server = self.server.unwrap_or(0);
        if !self.send("moveUserToChannel", |live| {
            let user = |id: &Id| json!({ "userId": live.ids.name(*id), "serverId": live.ids.name(server), "channelId": live.ids.name(to) });
            users.iter().map(user).collect()
        }) {
            users.iter().for_each(|user| self.move_member(*user, to));
        }
    }

    /// Takes members out of the voice group; they may come back.
    pub fn kick_members(&mut self, users: &[Id]) {
        let server = self.server.unwrap_or(0);
        if !self.send("blockUserFromServer", |live| users.iter().map(|id| json!({ "userId": live.ids.name(*id), "serverId": live.ids.name(server) })).collect()) {
            self.queue.retain(|user| !users.contains(user));
            self.members.iter_mut().filter(|member| users.contains(&member.user.id)).for_each(|member| member.channel = None);
        }
    }

    pub fn send_channel_message(&mut self, content: &str) {
        let content = content.trim();
        if content.is_empty() {
            return;
        }
        self.last_message_at = time::now();
        if !self.send_here("sendChannelMessage", |live| json!({ "channelId": live.ids.name(self.channel), "preset": { "type": "general", "content": content } })) {
            let message = Message { kind: MessageKind::General, sender: Some(self.sender()), content: content.to_owned(), at: time::now(), about: None };
            self.messages.push(message);
        }
    }

    /// Shows a notice in one channel, or in all.
    pub fn broadcast(&mut self, channel: Option<Id>, content: String) {
        let is_live = self.send_here("sendActionMessage", |live| {
            let mut payload = json!({ "preset": { "type": "alert", "content": content } });
            if let Some(channel) = channel {
                payload["channelId"] = live.ids.name(channel).into();
            }
            payload
        });
        if !is_live && channel.is_none_or(|channel| channel == self.channel) {
            self.action_message = Some(Message { kind: MessageKind::Alert, sender: None, content, at: time::now(), about: None });
        }
    }

    // Members

    fn edit_member(&mut self, server: Id, id: Id, event: &'static str, payload: impl FnOnce(&Live) -> Value, change: impl FnOnce(&mut Member)) {
        let is_live = self.send(event, |live| {
            let mut payload = payload(live);
            payload["userId"] = live.ids.name(id).into();
            payload["serverId"] = live.ids.name(server).into();
            vec![payload]
        });
        if !is_live && let Some(member) = self.member_mut(id) {
            change(member);
        }
    }

    pub fn set_nickname(&mut self, server: Id, id: Id, nickname: Option<String>) {
        let name = nickname.clone();
        self.edit_member(server, id, "editMember", |_| json!({ "update": { "nickname": name } }), |member| member.nickname = nickname);
    }

    /// Makes someone a member, moderator or administrator. The levels between are given for a channel and what is under it.
    pub fn set_permission(&mut self, server: Id, id: Id, wanted: u8, is_set: bool, channel: Id) {
        let level = if is_set { wanted } else { permission::MEMBER };
        let update = json!({ "permissionLevel": level });
        let change = |member: &mut Member| member.permission = level;
        if wanted >= permission::SERVER_ADMIN {
            return self.edit_member(server, id, "editServerPermission", |_| json!({ "update": update }), change);
        }
        self.edit_member(server, id, "editChannelPermission", |live| json!({ "channelId": live.ids.name(channel), "update": update }), change);
    }

    pub fn mute(&mut self, id: Id, is_text: bool, is_muted: bool) {
        let channel = self.member(id).and_then(|member| member.channel).unwrap_or(self.channel);
        let mute = if is_text { json!({ "isTextMuted": is_muted }) } else { json!({ "isVoiceMuted": is_muted }) };
        self.edit_member(
            self.server.unwrap_or(0),
            id,
            "muteUserInChannel",
            |live| json!({ "channelId": live.ids.name(channel), "mute": mute }),
            |member| if is_text { member.is_text_muted = is_muted } else { member.is_voice_muted = is_muted },
        );
    }

    /// Somebody stops being a member, maybe the user.
    pub fn terminate(&mut self, id: Id, server: Id) {
        if self.send("terminateMember", |live| vec![json!({ "userId": live.ids.name(id), "serverId": live.ids.name(server) })]) {
            return;
        }
        if id == self.user.id {
            if let Some(server) = self.servers.iter_mut().find(|item| item.id == server) {
                server.permission = permission::GUEST;
            }
        } else if let Some(member) = self.member_mut(id) {
            member.permission = permission::GUEST;
            member.nickname = None;
        }
    }

    /// Takes a member out of the voice group and keeps them out until then; -1 is for good.
    pub fn remove_member(&mut self, server: Id, id: Id, until: i64) {
        if self.is_live() {
            self.edit_member(server, id, "blockUserFromServer", |_| json!({ "blockedUntil": until_ms(until) }), |_| {});
            return self.terminate(id, server);
        }
        self.queue.retain(|user| *user != id);
        if let Some(member) = self.member_mut(id) {
            member.channel = None;
            member.blocked_until = Some(until);
        }
    }

    /// Sends a member from their channel to the lobby and keeps them out of the channel until then.
    pub fn remove_from_channel(&mut self, id: Id, until: i64) {
        let from = self.member(id).and_then(|member| member.channel);
        if self.is_live() {
            return self.edit_member(self.server.unwrap_or(0), id, "blockUserFromChannel", |live| json!({ "channelId": live.ids.name(from.unwrap_or(0)), "blockedUntil": until_ms(until) }), |_| {});
        }
        if let Some(lobby) = self.channels.iter().find(|channel| channel.is_lobby).map(|channel| channel.id) {
            self.move_member(id, lobby);
        }
        if let Some(member) = self.member_mut(id) {
            member.channel_block = from.map(|from| (from, until));
        }
    }

    /// Lets a member back into the voice group, or into a channel.
    pub fn unblock(&mut self, server: Id, id: Id, channel: Option<Id>) {
        match channel {
            None => self.edit_member(server, id, "unblockUserFromServer", |_| json!({}), |member| member.blocked_until = None),
            Some(channel) => self.edit_member(server, id, "unblockUserFromChannel", |live| json!({ "channelId": live.ids.name(channel) }), |member| member.channel_block = None),
        }
    }

    pub fn apply_member(&mut self, server: Id, description: &str) {
        if self.applied.insert(server, description.to_owned()).is_none() {
            self.send("sendMemberApplication", |live| vec![json!({ "serverId": live.ids.name(server), "preset": { "description": description } })]);
        } else {
            self.send("editMemberApplication", |live| vec![json!({ "serverId": live.ids.name(server), "update": { "description": description } })]);
        }
    }

    pub fn invite_member(&mut self, server: Id, id: Id, description: &str) {
        let is_new = self.invited.insert((server, id), description.to_owned()).is_none();
        let (event, part) = if is_new { ("sendMemberInvitation", "preset") } else { ("editMemberInvitation", "update") };
        self.send(event, |live| vec![json!({ "receiverId": live.ids.name(id), "serverId": live.ids.name(server), part: { "description": description } })]);
    }

    /// Answers the invitations of these voice groups to become a member.
    pub fn answer_invitations(&mut self, servers: &[Id], is_accepted: bool) {
        let event = if is_accepted { "acceptMemberInvitation" } else { "rejectMemberInvitation" };
        if self.send(event, |live| servers.iter().map(|id| json!({ "serverId": live.ids.name(*id) })).collect()) {
            return;
        }
        self.invitations.retain(|invitation| !servers.contains(&invitation.server));
        for server in self.servers.iter_mut().filter(|server| is_accepted && servers.contains(&server.id)) {
            server.permission = server.permission.max(permission::MEMBER);
        }
    }

    /// Accepts or refuses someone who asked to become a member.
    pub fn answer_member(&mut self, server: Id, id: Id, is_accepted: bool) {
        let event = if is_accepted { "approveMemberApplication" } else { "rejectMemberApplication" };
        if self.send(event, |live| vec![json!({ "userId": live.ids.name(id), "serverId": live.ids.name(server) })]) {
            return;
        }
        let Some(index) = self.member_applications.iter().position(|application| application.sender.id == id) else { return };
        let user = self.member_applications.remove(index).sender;
        if !is_accepted {
            return;
        }
        match self.member_mut(id) {
            Some(member) => member.permission = permission::MEMBER,
            None => self.members.push(Member {
                user,
                nickname: None,
                permission: permission::MEMBER,
                highest: 0,
                contribution: 0,
                joined_at: time::now(),
                channel: None,
                entered_at: 0,
                is_text_muted: false,
                is_voice_muted: false,
                is_speaking: false,
                blocked_until: None,
                channel_block: None,
            }),
        }
    }

    // The microphone queue. `place` counts from 0, the one who speaks.

    /// Takes the microphone or gives it back.
    pub fn toggle_mic(&mut self) {
        let user = self.user.id;
        let has_mic = self.queue.contains(&user);
        if self.send_to_queue(if has_mic { "leaveQueue" } else { "joinQueue" }, 0, None) {
            return;
        }
        if has_mic { self.queue.retain(|id| *id != user) } else { self.queue.push(user) }
    }

    /// Speaks at once, before everybody who waits.
    pub fn take_mic_directly(&mut self) {
        if !self.send_to_queue("joinQueue", 0, Some(-1)) {
            self.queue.insert(0, self.user.id);
        }
    }

    pub fn add_to_queue(&mut self, id: Id, channel: Id) {
        if !self.send_here("addUserToQueue", |live| json!({ "userId": live.ids.name(id), "channelId": live.ids.name(channel) })) {
            self.queue.push(id);
        }
    }

    pub fn move_in_queue(&mut self, id: Id, from: usize, to: usize) {
        if !self.send_to_queue("moveUserQueuePosition", id, Some(to as i64)) {
            let start = self.queue_direct;
            let member = self.queue.remove(start + from);
            self.queue.insert(start + to, member);
        }
    }

    pub fn remove_from_queue(&mut self, id: Id) {
        if !self.send_to_queue("removeUserFromQueue", id, None) {
            self.queue.retain(|member| *member != id);
        }
    }

    pub fn clear_queue(&mut self) {
        if !self.send_to_queue("clearQueue", 0, None) {
            self.queue.truncate(1);
        }
    }

    pub fn add_queue_time(&mut self, id: Id) {
        self.send_to_queue("increaseUserQueueTime", id, None);
    }

    /// Whether moderators decide when the next one speaks.
    pub fn control_queue(&mut self) {
        if !self.send_to_queue("controlQueue", 0, None) {
            self.is_queue_controlled = !self.is_queue_controlled;
        }
    }

    // Made-up data

    /// An id that nothing has yet.
    fn next_id(&self) -> Id {
        let channels = self.channels.iter().map(|channel| channel.id);
        let groups = self.friend_groups.iter().map(|group| group.id);
        channels.chain(groups).chain(self.servers.iter().map(|server| server.id)).max().unwrap_or(0) + 1
    }

    fn sender(&self) -> Sender {
        let member = self.member(self.user.id);
        Sender {
            id: self.user.id,
            name: member.map_or(self.user.name.as_str(), Member::display_name).to_owned(),
            gender: self.user.gender,
            permission: member.map_or(permission::GUEST, |member| member.permission),
            vip: self.user.vip,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::live::tests::*, *};

    fn sent(store: &Store) -> Vec<(&'static str, Vec<Value>)> {
        store.live.as_ref().unwrap().link.sent.take()
    }

    #[test]
    fn the_others_move_up_when_someone_becomes_second_in_the_queue() {
        let mut store = crate::data::sample_store();
        store.queue = vec![10, 201, 202, 203];
        store.move_in_queue(203, 3, 1);
        assert_eq!(store.queue, [10, 203, 201, 202]);
    }

    #[test]
    fn who_came_last_into_a_channel_stands_first() {
        let mut store = crate::data::sample_store();
        let names = |store: &Store, channel: Id| store.members_in(channel).iter().map(|member| member.user.id).collect::<Vec<_>>();
        assert_eq!(names(&store, 2), [10, 201, 202, 203, 204]);
        store.move_member(202, 3);
        store.move_member(201, 3);
        store.move_member(203, 3);
        assert_eq!(names(&store, 3), [203, 201, 202]);

        let mut store = session();
        for (id, at) in [("x", 2_000), ("y", 3_000)] {
            store.receive("serverOnlineMemberAdd", &[json!({ "data": { "userId": id, "name": id, "currentChannelId": "c2", "properties": { "serverId": "s", "lastJoinChannelAt": at } } })]);
        }
        let place = |store: &Store, name: &str| store.members.iter().position(|member| member.user.name == name);
        assert!(place(&store, "x") < place(&store, "y"));
        let channel = store.members.iter().find(|member| member.user.name == "x").unwrap().channel.unwrap();
        let order: Vec<&str> = store.members_in(channel).iter().map(|member| member.user.name.as_str()).filter(|name| ["x", "y"].contains(name)).collect();
        assert_eq!(order, ["y", "x"]);
    }

    #[test]
    fn only_what_changed_is_sent() {
        let mut store = session();
        let mut server = store.current_server();
        server.slogan = "new".into();
        store.edit_server(server);
        store.edit_server(store.current_server());
        assert_eq!(sent(&store), [("editServer", vec![json!({ "serverId": "s", "update": { "slogan": "new" } })])]);
        let channel = store.channel;
        store.change_channel(channel, |channel| channel.voice_mode = VoiceMode::Queue);
        assert_eq!(sent(&store), [("editChannel", vec![json!({ "serverId": "s", "channelId": "c1", "update": { "voiceMode": "queue" } })])]);
        store.set_status(Status::Dnd);
        assert_eq!(sent(&store), [("editUser", vec![json!({ "update": { "status": "dnd" } })])]);
    }

    #[test]
    fn a_request_changes_nothing_here() {
        let mut store = session();
        store.toggle_mic();
        store.send_channel_message(" <p>hi</p> ");
        let a = id(&mut store, "a");
        store.mute(a, true, true);
        assert_eq!((store.queue.len(), store.messages.len(), store.member(a).unwrap().is_text_muted), (0, 0, false));
        assert_eq!(
            sent(&store),
            [
                ("joinQueue", vec![json!({ "serverId": "s", "channelId": "c1" })]),
                ("sendChannelMessage", vec![json!({ "serverId": "s", "channelId": "c1", "preset": { "type": "general", "content": "<p>hi</p>" } })]),
                ("muteUserInChannel", vec![json!({ "serverId": "s", "channelId": "c1", "userId": "a", "mute": { "isTextMuted": true } })]),
            ]
        );
    }

    #[test]
    fn channels_without_a_service_get_their_new_numbers_too() {
        let mut store = crate::data::sample_store();
        let numbers = |store: &Store| store.channels.iter().map(|channel| (channel.id, channel.order)).collect::<Vec<_>>();
        store.order_channels(&[1, 2, 4, 3, 5, 7, 6, 8]);
        assert_eq!(numbers(&store), [(1, 0), (2, 0), (4, 1), (3, 2), (5, 3), (7, 0), (6, 1), (8, 4)]);
        store.create_channel("new".into(), Some(5));
        assert_eq!(store.channels.last().unwrap().order, 2);
    }

    #[test]
    fn a_new_order_counts_without_the_lobby() {
        let mut store = session();
        let ids = ["c0", "c2", "c1"].map(|name| id(&mut store, name));
        store.order_channels(&ids);
        let orders: Vec<(String, i64)> = sent(&store)[0].1.iter().map(|payload| (payload["channelId"].as_str().unwrap().to_owned(), payload["update"]["order"].as_i64().unwrap())).collect();
        assert_eq!(orders, [("c1".to_owned(), 1), ("c2".to_owned(), 0)]);
    }
}
