//! The list of messages in a channel or a conversation.

use super::{
    markdown,
    menu::{Items, Menu, item},
    server,
    widgets::{permission_icon, vip_icon},
};
use crate::{
    app::App,
    data::{Id, Message, MessageKind, Sender, permission, time},
    dom::{El, div},
    popups::Popup,
};

/// Messages of one sender within five minutes stand under one name.
const GROUP_SECONDS: i64 = 5 * 60;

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
    div("truncate cursor-pointer hover:underline").class(color).text(sender.name.clone()).click(move |app, _| app.open(Popup::UserInfo(id)))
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
                .child(div("shrink-0 ml-[5px] text-text-message-time").text(time::stamp(group.first.at)))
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
                .child(div("shrink-0 ml-[5px] text-text-color-quinary").text(time::stamp(group.first.at))),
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
    div(look).child(markdown::prompt(&message.content, icon, is_channel))
}

fn sender_menu(app: &App, id: Id) -> Vec<super::menu::Item> {
    let rights = server::Rights::over(app, id);
    Items::default()
        .add_if(!rights.is_self, item("direct-message", move |app, _| app.open(Popup::DirectMessage(id))))
        .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
        .add_if(rights.can_kick_from_channel && rights.is_in_same_channel, item("kick-channel", move |app, _| app.open(Popup::KickFromChannel(id))))
        .add_if(rights.can_kick_from_server, item("kick-server", move |app, _| app.open(Popup::KickFromServer(id))))
        .add_if(rights.can_kick_from_server, item("block", move |app, _| app.open(Popup::BlockMember(id))))
        .add_if(rights.can_invite, item("invite-to-be-member", move |app, _| app.open(Popup::InviteMember(id))))
        .add_if(rights.can_manage, server::member_management(app, id, true))
        .build()
}
