//! The list of messages in a channel or a conversation.

use eframe::egui::{Context, Key};

use super::{
    markdown,
    menu::{Items, Menu, item},
    server,
    widgets::{permission_icon, vip_icon},
};
use crate::{
    app::{App, Screen},
    data::{Id, Message, MessageKind, Sender, permission, time},
    dom::{El, Event, div},
    i18n::tf,
    popups::Popup,
};

/// Messages of one sender within five minutes stand under one name.
const GROUP_SECONDS: i64 = 5 * 60;
/// Name of the list of messages in its window.
pub const LIST: &str = "messages";

struct Group<'a> {
    first: &'a Message,
    contents: Vec<&'a str>,
}

/// `is_channel` is for the messages in a channel, whose lines are closer; the others are those of a conversation.
pub fn view<'a>(messages: impl Iterator<Item = &'a Message>, is_channel: bool) -> El {
    let mut groups: Vec<Group> = Vec::new();
    for message in messages {
        let sender = message.sender.as_ref().map(|sender| sender.id);
        match groups.last_mut() {
            Some(group)
                if sender.is_some() && group.first.sender.as_ref().map(|s| s.id) == sender && message.at - group.first.at <= GROUP_SECONDS =>
            {
                group.contents.push(&message.content);
            }
            _ => groups.push(Group { first: message, contents: vec![&message.content] }),
        }
    }
    let mut before: Option<bool> = None;
    let rows = groups.into_iter().map(|group| {
        let is_notice = group.first.sender.is_none();
        // Notices stand apart from each other and a little more from messages.
        let gap = match before.replace(is_notice) {
            Some(before) if is_channel && before != is_notice => "mt-[6px]",
            Some(true) if is_channel && is_notice => "mt-[3px]",
            _ => "",
        };
        let row = match &group.first.sender {
            Some(sender) if is_channel => in_channel(sender, &group),
            Some(sender) => in_conversation(sender, &group),
            None => notice(group.first, is_channel),
        };
        row.class(gap)
    });
    div("relative flex flex-1 flex-col shrink-0 min-w-0 max-w-full").class(if is_channel { "channel-log" } else { "gap-[5px]" }).children(rows)
}

fn sender_name(sender: &Sender, usual: &'static str) -> El {
    let id = sender.id;
    let color = if sender.vip > 0 { "text-text-vip-name hover:text-text-vip-name-hover" } else { usual };
    div("truncate cursor-pointer select-text hover:underline").class(color).text(sender.name.clone()).click(move |app, _| app.open(Popup::UserInfo(id)))
}

fn in_channel(sender: &Sender, group: &Group) -> El {
    let id = sender.id;
    let (is_moderator, has_vip) = (sender.permission >= permission::CHANNEL_MOD, sender.vip > 0);
    div("flex shrink-0 flex-col items-start min-w-0")
        .child(
            div("flex items-end max-w-full pl-[13px] overflow-hidden")
                .class_if(is_moderator || has_vip, "min-h-[20px]")
                .when(is_moderator, |el| el.child(permission_icon(sender.gender, sender.permission).class("self-start mt-px")))
                .when(has_vip, |el| el.child(vip_icon(sender.vip).class("self-start mt-[2px] mr-[5px]")))
                .child(sender_name(sender, "text-text-message-name"))
                .child(div("shrink-0 ml-[5px] text-text-message-time select-text").text(time::stamp(group.first.at)))
                .menu(move |app, event| {
                    let items = sender_menu(app, id);
                    app.win().menu = Some(Menu::at_pointer(event, items));
                }),
        )
        .child(div("flex flex-col gap-[3px] items-start max-w-full pl-[30px]").children(group.contents.iter().map(|content| markdown::log(content))))
}

fn in_conversation(sender: &Sender, group: &Group) -> El {
    div("flex shrink-0 flex-col gap-[3px] items-start justify-start min-w-0")
        .child(
            div("flex flex-row gap-[3px] items-center max-w-full overflow-hidden")
                .child(sender_name(sender, "text-text-username"))
                .child(div("shrink-0 ml-[5px] text-text-color-quinary select-text").text(time::stamp(group.first.at))),
        )
        .children(group.contents.iter().map(|content| markdown::view(content)))
}

fn notice(message: &Message, is_channel: bool) -> El {
    let icon = match message.kind {
        MessageKind::Warn => "channel/NT_WARNING.png",
        MessageKind::Alert => "channel/NT_ANNOUNCEMENT.png",
        _ => "channel/NT_NOTIFY.png",
    };
    let look = if is_channel { "shrink-0 min-w-0 pt-[4px] pl-[10px] text-text-message-prompt" } else { "shrink-0 min-w-0" };
    let about = message.about;
    div(look).child(markdown::prompt(&message.content, icon, is_channel)).menu(move |app, event| {
        if let Some(id) = about {
            let items = vec![item("view-profile", move |app: &mut App, _: &Event| app.open(Popup::UserInfo(id)))];
            app.win().menu = Some(Menu::at_pointer(event, items));
        }
    })
}

fn sender_menu(app: &App, id: Id) -> Vec<super::menu::Item> {
    let channel = app.store.channel;
    let rights = server::Rights::over(app, id, channel);
    // Those who have left since are only known from what they wrote.
    let member = app.store.members.iter().find(|member| member.user.id == id);
    let sent = app.store.messages.iter().rev().filter_map(|message| message.sender.as_ref()).find(|sender| sender.id == id);
    let level = member.map(|member| member.permission).or(sent.map(|sender| sender.permission)).unwrap_or(permission::GUEST);
    let is_lower = !rights.is_self && level < rights.own;
    let is_admin = rights.own >= permission::SERVER_ADMIN;
    let is_here = member.is_some_and(|member| member.channel == Some(channel)) && !app.store.current_channel().is_lobby;
    let can_manage = is_lower && level >= permission::MEMBER && rights.is_moderator;
    Items::default()
        .add_if(!rights.is_self, item("direct-message", move |app, _| app.open(Popup::DirectMessage(id))))
        .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
        .add_if(is_lower && is_here && rights.is_moderator, item("kick-channel", move |app, _| app.open(Popup::KickFromChannel(id))))
        .add_if(is_lower && member.is_some() && is_admin, item("kick-server", move |app, _| app.open(Popup::KickFromServer(id))))
        .add_if(is_lower && is_admin, item("block", move |app, _| app.open(Popup::BlockMember(id))))
        .add_if(!rights.is_self && level < permission::MEMBER && is_admin, item("invite-to-be-member", move |app, _| app.open(Popup::InviteMember(id))))
        .add_some(server::member_management(app, id, level, Some(channel)).filter(|_| can_manage))
        .build()
}

/// What came while the user reads older messages.
#[derive(Default)]
pub struct Unread {
    /// How many messages there were in the last frame.
    known: usize,
    count: usize,
}

impl Unread {
    /// Follows the list. `is_other` says that the last message is from somebody else; `is_near_end`, that the user sees the newest ones.
    /// Returns whether the list has to go to its end.
    fn follow(&mut self, total: usize, is_other: bool, is_near_end: bool) -> bool {
        let new = total.saturating_sub(self.known);
        let is_shown = new > 0 && !is_other;
        self.count = if is_shown || is_near_end || total < self.known { 0 } else { self.count + new };
        self.known = total;
        is_shown
    }

    pub fn forget(&mut self) {
        self.count = 0;
    }

    /// Says how many there are, at the top of the list. In a conversation a click also leads to them.
    pub fn view(&self, act: impl FnOnce(&mut App, &Event) + 'static) -> Option<El> {
        let note = div("absolute right-[10px] h-[24px] px-[5px] text-[12px] leading-[24px] text-text-inverse text-center bg-unread-badge rounded-[12px] cursor-pointer hover:bg-unread-badge-hover");
        (self.count > 0).then(|| note.text(tf("has-new-message", &[&self.count.to_string()])).click(act))
    }
}

/// Counts the messages that came to the list of the current window. Escape shows the newest ones.
pub fn follow(app: &mut App, ctx: &Context) {
    let own = app.store.user.id;
    let is_other = |message: &Message| message.sender.as_ref().is_some_and(|sender| sender.id != own);
    let (total, is_other) = match app.popup() {
        Some(Popup::DirectMessage(with)) => {
            let mut conversation = app.store.direct_messages.iter().filter(|(id, _)| id == with).map(|(_, message)| message);
            let last = conversation.next_back().map(is_other);
            (conversation.count() + usize::from(last.is_some()), last == Some(true))
        }
        None if app.screen == Screen::Server => (app.store.messages.len(), app.store.messages.last().is_some_and(is_other)),
        _ => return,
    };
    let is_escape = ctx.input(|i| i.key_pressed(Key::Escape));
    let window = app.win();
    let is_near_end = window.dom.is_near_end(LIST);
    if window.unread.follow(total, is_other, is_near_end) || is_escape {
        window.unread.forget();
        window.dom.go_to_end(LIST);
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_messages_are_counted_while_the_user_reads_older_ones() {
        let mut unread = Unread::default();
        let mut after = |total, is_other, is_near_end| (unread.follow(total, is_other, is_near_end), unread.count);
        assert_eq!(after(20, true, true), (false, 0));
        assert_eq!(after(21, true, false), (false, 1));
        assert_eq!(after(23, true, false), (false, 3));
        assert_eq!(after(23, true, false), (false, 3));
        assert_eq!(after(23, true, true), (false, 0), "the user scrolled down");
        assert_eq!(after(24, true, false), (false, 1));
        assert_eq!(after(25, false, false), (true, 0), "an own message or a notice is shown at once");
        assert_eq!(after(26, true, false), (false, 1));
        assert_eq!(after(0, false, false), (false, 0), "another channel");
    }
}
