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

/// `is_channel` adds permission icons and the menu of a member.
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
    div("relative flex flex-1 flex-col gap-[5px] min-w-0 max-w-full").children(groups.into_iter().map(|group| match &group.first.sender {
        Some(sender) => from_sender(sender, &group, is_channel),
        None => notice(group.first),
    }))
}

fn from_sender(sender: &Sender, group: &Group, is_channel: bool) -> El {
    let id = sender.id;
    let color = if sender.vip > 0 { "text-text-vip-name hover:text-text-vip-name-hover" } else { "text-text-username" };
    div("flex flex-col gap-[3px] items-start justify-start shrink-0 min-w-0")
        .child(
            div("flex flex-row gap-[3px] items-center overflow-hidden")
                .when(is_channel && sender.permission >= permission::CHANNEL_MOD, |el| el.child(permission_icon(sender.gender, sender.permission)))
                .when(is_channel && sender.vip > 0, |el| el.child(vip_icon(sender.vip)))
                .child(div("truncate cursor-pointer hover:underline").class(color).text(sender.name.clone()).click(move |app, _| app.open(Popup::UserInfo(id))))
                .child(div("min-w-fit ml-[5px] text-text-color-quinary").text(time::stamp(group.first.at)))
                .when(is_channel, |el| {
                    el.menu(move |app, event| {
                        let items = sender_menu(app, id);
                        app.win().menu = Some(Menu::at_pointer(event, items));
                    })
                }),
        )
        .children(group.contents.iter().map(|content| markdown::view(content, markdown::Size::Small)))
}

pub fn notice(message: &Message) -> El {
    let icon = match message.kind {
        MessageKind::Warn => "bg-[url('/channel/NT_WARNING.svg')]",
        MessageKind::Alert => "bg-[url('/channel/NT_ANNOUNCEMENT.svg')]",
        _ => "bg-[url('/channel/NT_NOTIFY.svg')]",
    };
    div("flex flex-row gap-[3px] items-start justify-start shrink-0 min-w-0")
        .child(div("w-[12px] min-w-[12px] h-[12px] mt-[4px] bg-no-repeat bg-center").class(icon))
        .child(markdown::view(&message.content, markdown::Size::Small))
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
        .add_if(rights.can_manage, server::member_management(app, id))
        .build()
}
