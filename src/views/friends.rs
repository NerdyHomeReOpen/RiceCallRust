//! Friends page: own signature, friend groups, what friends did lately.

use super::{
    emoji, framed_avatar,
    menu::{Items, Menu, item, named, separator, submenu},
    widgets::{badge_list, level_icon, vip_icon},
};
use crate::{
    app::{App, Window},
    data::{Activity, Friend, Id, Relation, Status, time},
    dom::{El, div, image, input, textarea},
    i18n::t,
    popups::Popup,
};

pub const SIDEBAR_WIDTH: f32 = 280.0;

pub fn view(app: &App, window: &Window) -> El {
    div("flex flex-1 flex-col w-full min-w-0 min-h-0").child(header(app)).child(
        div("flex flex-1 min-h-0")
            .child(sidebar(app, window))
            .child(resize_handle("friends-sidebar"))
            .child(content(app)),
    )
}

/// Width of a sidebar that the user can change by dragging its edge.
pub fn sidebar_width(window: &Window, name: &str) -> f32 {
    match window.get(name) {
        0 => SIDEBAR_WIDTH,
        width => width as f32,
    }
}

pub fn resize_handle(name: &'static str) -> El {
    div("resize-handle").drag(move |app, event| {
        let width = event.pos.x.clamp(SIDEBAR_WIDTH, (app.main_size.x - 500.0).max(SIDEBAR_WIDTH));
        app.win().set(name, width as i64);
    })
}

fn header(app: &App) -> El {
    let user = &app.store.user;
    div("flex gap-[5px] items-center shrink-0 h-[50px] px-[10px] py-[4px]")
        .child(framed_avatar(&user.avatar))
        .child(
            div("flex flex-col justify-between h-[40px] overflow-hidden")
                .child(
                    div("flex gap-[2px] items-center")
                        .child(div("min-w-[16px] min-h-[16px] bg-[url('/im/LV.svg')] bg-no-repeat"))
                        .child(level_icon(user, true))
                        .child(div("min-w-[16px] min-h-[16px] ml-[20px] bg-[url('/silver_pea.svg')] bg-no-repeat bg-cover"))
                        .child(div("text-text-color-quaternary text-left").text("0"))
                        .when(user.vip > 0, |el| el.child(vip_icon(user.vip))),
                )
                .child(div("flex gap-[2px] items-center").child(badge_list(user, 5))),
        )
        .child(
            div("flex gap-[5px] items-center w-[60%] h-[40px] px-[5px] py-[2px] ml-[100px] border border-transparent focus-within:border-border focus-within:rounded-[3px]")
                .child(
                    textarea("signature", "flex-1 h-full").placeholder(t("signature-placeholder")).max_len(100).enter(|app, event| {
                        app.store.user.signature = app.inputs.get("signature").to_owned();
                        event.ctx.memory_mut(|memory| memory.stop_text_input());
                    }),
                )
                .child(emoji::button(false, || {
                    emoji::Picker::new(false, |app, code| {
                        let text = format!("{}{code}", app.inputs.get("signature"));
                        app.inputs.set("signature", text);
                    })
                })),
        )
}

fn sidebar(app: &App, window: &Window) -> El {
    let is_recent = window.is("friends-recent");
    let tab = |is_selected: bool, icon: &'static str, value: i64| {
        div("flex flex-1 items-center justify-center w-[136px] h-[36px] text-center cursor-pointer bg-[url('/friend_tab_item_bg.svg')]")
            .class(if is_selected { "bg-position-[0_-36px]" } else { "bg-position-[0_0]" })
            .child(div("min-w-[16px] min-h-[16px] bg-no-repeat").class(icon).class(if is_selected { "bg-position-[-64px_0]" } else { "bg-position-[0_0]" }))
            .click(move |app, _| app.win().set("friends-recent", value))
    };
    let button = "flex items-center justify-center px-[20px] py-[4px] text-text-color-quaternary text-left cursor-pointer bg-background border border-border rounded-[5px] hover:bg-hover";
    let query = app.inputs.get("friends/search").trim().to_lowercase();
    let friends: Vec<&Friend> = app.store.friends.iter().filter(|friend| friend.user.name.to_lowercase().contains(&query)).collect();
    let mut groups = vec![Group::Default];
    groups.extend(app.store.friend_groups.iter().map(|group| Group::Own(group.id, &group.name)));
    groups.extend([Group::Strangers, Group::Blocked]);
    let list = "flex flex-1 flex-col min-w-0 min-h-0 p-[10px] overflow-y-auto";
    div("flex flex-col shrink-0 min-w-[280px] min-h-0 bg-sidebar")
        .w(sidebar_width(window, "friends-sidebar"))
        .child(
            div("flex items-center justify-evenly shrink-0 w-full h-[36px] cursor-pointer")
                .child(tab(!is_recent, "bg-[url('/im/friend_list_page.svg')]", 0))
                .child(tab(is_recent, "bg-[url('/im/recently_list_page.svg')]", 1)),
        )
        .child(
            div("group flex items-center shrink-0 pl-[10px] bg-background border-y border-y-border")
                .child(div("min-w-[20px] min-h-[20px] bg-[url('/channel/channel_search.svg')] bg-no-repeat bg-position-[0_0] group-hover:bg-position-[-20px_0]"))
                .child(input("friends/search", "flex-1 w-[125px] p-[5px]").placeholder(t("search-friend-placeholder")))
                .child(div("min-w-[29px] min-h-[30px] cursor-pointer bg-[url('/channel/search_pre.svg')] bg-no-repeat bg-position-[0_0] hover:bg-position-[-29px_0] active:bg-position-[-58px_0]"))
                .child(div("min-w-[29px] min-h-[30px] cursor-pointer bg-[url('/channel/search_next.svg')] bg-no-repeat bg-position-[0_0] hover:bg-position-[-29px_0] active:bg-position-[-58px_0]")),
        )
        .child(if is_recent {
            div(list).key("recent")
        } else {
            div(list).key("friends").child(div("flex-1").children(groups.into_iter().map(|group| group_tab(app, group, &friends))))
        })
        .child(
            div("flex gap-[10px] items-center justify-center shrink-0 p-[6px] bg-sidebar border-t border-t-border")
                .child(
                    div(button)
                        .child(div("min-w-[16px] min-h-[16px] mr-[5px] bg-no-repeat bg-[url('/im/add_group.svg')]"))
                        .text(t("create-friend-group"))
                        .click(|app, _| app.open(Popup::CreateFriendGroup)),
                )
                .child(
                    div(button)
                        .child(div("min-w-[16px] min-h-[16px] mr-[5px] bg-no-repeat bg-[url('/im/add_friend.svg')]"))
                        .text(t("add-friend"))
                        .click(|app, _| app.open(Popup::SearchUser)),
                ),
        )
}

/// The fixed groups and those the user made.
#[derive(Clone, Copy)]
enum Group<'a> {
    Default,
    Own(Id, &'a str),
    Strangers,
    Blocked,
}

impl Group<'_> {
    fn contains(self, friend: &Friend) -> bool {
        let is_stranger = friend.relation == Relation::Stranger;
        match self {
            Self::Blocked => friend.is_blocked,
            Self::Strangers => !friend.is_blocked && is_stranger,
            Self::Default => !friend.is_blocked && !is_stranger && friend.group.is_none(),
            Self::Own(id, _) => !friend.is_blocked && !is_stranger && friend.group == Some(id),
        }
    }

    fn name(self) -> String {
        match self {
            Self::Default => t("my-friends"),
            Self::Own(_, name) => name.into(),
            Self::Strangers => t("stranger"),
            Self::Blocked => t("blacklist"),
        }
    }

    fn key(self) -> String {
        match self {
            Self::Default => "friend-group-default".into(),
            Self::Own(id, _) => format!("friend-group-{id}"),
            Self::Strangers => "friend-group-stranger".into(),
            Self::Blocked => "friend-group-blacklist".into(),
        }
    }
}

fn group_tab(app: &App, group: Group, friends: &[&Friend]) -> El {
    let key = group.key();
    let is_expanded = !app.collapsed.contains(&key);
    let mut inside: Vec<&Friend> = friends.iter().copied().filter(|friend| group.contains(friend)).collect();
    inside.sort_by_key(|friend| friend.user.status == Status::Offline);
    let online = inside.iter().filter(|friend| friend.user.status != Status::Offline).count();
    let count = match group {
        Group::Strangers | Group::Blocked => format!("({})", inside.len()),
        _ => format!("({online}/{})", inside.len()),
    };
    let own = if let Group::Own(id, _) = group { Some(id) } else { None };
    div("flex flex-col")
        .key(key.clone())
        .child(
            div("flex gap-[2px] items-center h-[25px] p-[5px] rounded-[3px] hover:bg-hover")
                .class_if(app.selected == key, "bg-selected")
                .child(div("min-w-[14px] min-h-[14px] bg-[url('/channel/channelIcon.svg')] bg-no-repeat").class(if is_expanded { "bg-position-[-14px_0]" } else { "bg-position-[0_0]" }))
                .child(div("truncate text-text-color-secondary").text(group.name()))
                .child(div("text-text-muted").text(count))
                .click(move |app, _| {
                    app.select(&key);
                    app.toggle_collapsed(&key);
                })
                .menu(move |app, event| {
                    let items = Items::default()
                        .add_if(own.is_some(), item("edit-friend-group-name", move |app, _| app.open(Popup::EditFriendGroupName(own.unwrap_or(0)))))
                        .add_if(own.is_some(), item("delete-friend-group", move |app, _| app.open(Popup::delete_friend_group(app, own.unwrap_or(0)))))
                        .build();
                    app.win().menu = (!items.is_empty()).then(|| Menu::at_pointer(event, items));
                }),
        )
        .when(is_expanded, |el| el.child(div("ml-[20px]").children(inside.into_iter().map(|friend| friend_tab(app, friend)))))
}

fn friend_tab(app: &App, friend: &Friend) -> El {
    let user = &friend.user;
    let id = user.id;
    let key = format!("friend-{id}");
    let is_friend = friend.relation == Relation::Friend;
    let is_shown_online = is_friend && user.status != Status::Offline && !friend.is_blocked;
    let server = friend.server.filter(|_| friend.relation != Relation::Pending).and_then(|id| app.store.server_by_id(id));
    let name = if friend.note.is_empty() { user.name.clone() } else { format!("{} ({})", friend.note, user.name) };
    let line = "max-w-full min-h-[18px] truncate text-text-color-quaternary";
    div("relative flex gap-[5px] items-center justify-start p-[5px] rounded-[3px]")
        .key(id)
        .class(if app.selected == key { "bg-selected" } else { "hover:bg-hover" })
        .child(
            div("relative")
                .class_if(!is_shown_online, "grayscale")
                .child(framed_avatar(&user.avatar))
                .when(is_shown_online && user.status != Status::Online, |el| {
                    el.child(div("absolute right-0 bottom-0 z-2 w-[13px] h-[13px] bg-[url('/user_state.svg')] bg-no-repeat").bg_pos(-13.0 * user.status.column(), 0.0))
                }),
        )
        .child(
            div("flex flex-1 flex-col justify-between h-[40px] overflow-hidden")
                .child(
                    div("flex gap-[2px] items-center")
                        .when(user.vip > 0, |el| el.child(vip_icon(user.vip)))
                        .child(div("truncate font-bold").class_if(user.vip > 0, "text-text-vip-name").text(name))
                        .child(level_icon(user, false))
                        .child(badge_list(user, 5)),
                )
                .child(match server {
                    _ if friend.relation == Relation::Pending => div(line).text(format!("({})", t("pending"))),
                    Some(server) => {
                        let server_id = server.id;
                        div("flex gap-[2px] items-center cursor-pointer")
                            .child(div("w-[16px] h-[18px] bg-[url('/mylocation.svg')] bg-no-repeat bg-center"))
                            .child(div("min-h-[18px] truncate leading-[18px] text-text-friend-server").text(server.name.clone()))
                            .click(move |app, _| app.join_server(server_id))
                    }
                    None => div(line).text(user.signature.clone()),
                }),
        )
        .click(move |app, _| app.select(&key))
        .double_click(move |app, _| app.open(Popup::DirectMessage(id)))
        .menu(move |app, event| {
            let items = friend_menu(app, id);
            app.win().menu = Some(Menu::at_pointer(event, items));
        })
}

fn friend_menu(app: &App, id: Id) -> Vec<super::menu::Item> {
    let Some(friend) = app.store.friend(id) else { return Vec::new() };
    let is_friend = friend.relation == Relation::Friend;
    let is_stranger = friend.relation == Relation::Stranger;
    let mut groups = vec![(None, t("my-friends"))];
    groups.extend(app.store.friend_groups.iter().map(|group| (Some(group.id), group.name.clone())));
    let groups: Vec<_> = groups
        .into_iter()
        .filter(|(group, _)| *group != friend.group)
        .map(|(group, name)| {
            named(name, move |app, _| {
                if let Some(friend) = app.store.friend_mut(id) {
                    friend.group = group;
                }
            })
        })
        .collect();
    let permissions = vec![item("hide-online-to-friend", |_, _| {}).disabled(true), item("notify-friend-online", |_, _| {}).disabled(true)];
    Items::default()
        .add(item("direct-message", move |app, _| app.open(Popup::DirectMessage(id))))
        .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
        .add_if(!is_friend, item("add-friend", move |app, _| app.open(Popup::ApplyFriend(id))))
        .add_if(is_friend, item("edit-note", move |app, _| app.open(Popup::EditFriendNote(id))))
        .add(separator())
        .add_if(is_friend, submenu("permission-setting", permissions).disabled(true))
        .add_if(!is_stranger && !friend.is_blocked && !groups.is_empty(), submenu("edit-friend-friend-group", groups))
        .add(item(if friend.is_blocked { "unblock" } else { "block" }, move |app, _| app.open(Popup::block_user(app, id))))
        .add_if(is_friend, item("delete-friend", move |app, _| app.open(Popup::delete_friend(app, id))))
        .add_if(friend.relation == Relation::Pending, item("delete-friend-application", move |app, _| app.store.friends.retain(|friend| friend.user.id != id)))
        .build()
}

fn content(app: &App) -> El {
    div("flex flex-1 flex-col min-w-[500px] min-h-0 bg-sidebar border-t border-t-border")
        .child(div("p-[10px] text-[13px] font-bold").text(t("friend-activity")))
        .child(div("flex flex-1 flex-col min-w-0 min-h-0 p-[10px] overflow-y-auto").child(div("flex flex-1 flex-col gap-[15px]").children(app.store.activities.iter().map(activity))))
}

fn activity(activity: &Activity) -> El {
    let user = &activity.user;
    let id = user.id;
    div("flex flex-row gap-[10px] items-center w-full").child(image(user.avatar.clone(), "w-[30px] h-[30px]")).child(
        div("flex flex-1 flex-col justify-between w-full overflow-hidden")
            .child(
                div("flex flex-row gap-[3px] items-center justify-between w-full min-w-0")
                    .when(user.vip > 0, |el| el.child(vip_icon(user.vip)))
                    .child(div("shrink-0 truncate text-text-username cursor-pointer hover:underline").text(user.name.clone()).click(move |app, _| app.open(Popup::UserInfo(id))))
                    .child(div("shrink-0 ml-auto text-text-color-quinary").text(time::ago(activity.at))),
            )
            .child(div("max-w-full min-h-[18px] truncate text-text-color-quaternary").text(activity.content.clone())),
    )
}
