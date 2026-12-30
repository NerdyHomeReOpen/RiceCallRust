//! Friends page: own signature, friend groups, what friends did lately.

use super::{
    emoji::{self, Tools},
    menu::{Items, Menu, item, named, planned, separator, submenu},
    widgets::{badge_list, level_icon, vip_icon},
};
use crate::{
    app::{App, Window},
    data::{Activity, Friend, Id, Relation, Status, User, time},
    dom::{El, div, image, input, textarea, txt},
    i18n::t,
    popups::Popup,
};

pub const SIDEBAR_WIDTH: f32 = 270.0;

pub fn view(app: &App, window: &Window) -> El {
    div("flex flex-1 flex-col w-full min-w-0 min-h-0").child(header(app)).child(
        div("flex flex-1 min-h-0 bg-friend-background")
            .child(sidebar(app, window))
            .child(resize_handle("friends-sidebar").class("min-w-px bg-bottom-bar-border"))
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
    div("resize-handle").drag(move |app, event| app.win().set(name, event.pos.x.clamp(200.0, 500.0).round() as i64))
}

fn save_signature(app: &mut App) {
    let signature = app.inputs.get("signature").to_owned();
    if signature != app.store.user.signature {
        app.store.edit_user(User { signature, ..app.store.user.clone() });
    }
}

fn header(app: &App) -> El {
    let user = &app.store.user;
    div("top-bar shrink-0 h-[49px] min-h-[49px] pt-[4px] pl-[4px]")
        .child(div("shrink-0 w-[40px] h-[40px] p-px bg-avatar-frame").child(image(user.avatar.clone(), "w-[38px] h-[38px]")))
        .child(
            div("flex shrink-0 flex-col w-[240px] pt-[2px] pl-[3px]")
                .child(
                    div("flex gap-[7px] h-[22px]")
                        .child(div("min-w-[16px] h-[16px] bg-[url('/im/LV.png')]"))
                        .child(level_icon(user, true))
                        .child(div("min-w-[16px] h-[16px] ml-[35px] bg-[url('/silver_pea.png')]"))
                        .child(div("leading-[16px] text-text-bottom-bar").text("0"))
                        .when(user.vip > 0, |el| el.child(vip_icon(user.vip).class("ml-[42px]"))),
                )
                .child(div("flex items-center h-[22px]").child(badge_list(user, 5))),
        )
        .child(
            div("group/signature flex flex-1 gap-[5px] items-center min-w-0 h-[30px] px-[2px] mt-[5px] mr-[80px] ml-[105px] bg-card-background border border-card-background rounded-[3px] focus-within:border-border")
                .child(
                    textarea("signature", "z-1 flex-1 w-0 h-full leading-[14px]")
                        .placeholder(t("signature-placeholder"))
                        .max_len(100)
                        .enter(|_, event| event.ctx.memory_mut(|memory| memory.stop_text_input()))
                        .blur(|app, _| save_signature(app)),
                )
                .child(
                    div("hidden group-focus-within/signature:flex shrink-0 w-[65px] h-[24px]")
                        .child(emoji::button(false, Tools::None, "signature").class("mt-[4px]"))
                        .child(div("w-[2px] h-[20px] mt-[2px] mr-[5px] ml-[6px] bg-[url('/channel/icon_v_split.png')]"))
                        // The click takes the focus, which saves the signature.
                        .child(div("button min-w-0 w-[30px] h-[18px] px-0 mt-[4px]").child(div("w-[22px] h-[9px] bg-[url('/im/btn_publish.png')]")).click(|_, _| {})),
                ),
        )
}

fn sidebar(app: &App, window: &Window) -> El {
    let is_recent = window.is("friends-recent");
    let tab = |is_selected: bool, icon: &'static str, value: i64| {
        div("friend-tab")
            .class_if(is_selected, "selected")
            .child(div("w-[16px] h-[16px]").bg_image(icon).class(if is_selected { "bg-position-[-64px_0]" } else { "bg-position-[0_0]" }))
            .click(move |app, _| app.win().set("friends-recent", value))
    };
    let step = "min-w-[29px] h-[30px] cursor-pointer bg-position-[0_0] hover:bg-position-[-29px_0] active:bg-position-[-58px_0]";
    let button = |icon: &'static str, label: &str| {
        div("button shrink min-w-[100px] h-auto min-h-[25px] px-[4px] text-text-bottom-bar").child(div("min-w-[16px] min-h-[16px] mr-[5px]").bg_image(icon)).child(txt(t(label)))
    };
    let query = app.inputs.get("friends/search").trim().to_lowercase();
    let friends: Vec<&Friend> = app.store.friends.iter().filter(|friend| friend.user.name.to_lowercase().contains(&query)).collect();
    let mut groups = vec![Group::Default];
    groups.extend(app.store.friend_groups.iter().map(|group| Group::Own(group.id, &group.name)));
    groups.extend([Group::Strangers, Group::Blocked]);
    let list = "flex flex-1 flex-col min-w-0 min-h-0 pl-[18px] overflow-y-auto [scrollbar-gutter:stable]";
    div("flex shrink-0 flex-col min-h-0")
        .w(sidebar_width(window, "friends-sidebar"))
        .child(
            div("flex shrink-0 gap-px w-full bg-friend-tabs")
                .child(tab(!is_recent, "im/friend_list_page.png", 0))
                .child(tab(is_recent, "im/recently_list_page.png", 1)),
        )
        .child(
            div("shrink-0 mt-[2px] mb-[15px]").child(
                div("search-box flex items-center w-full h-[31px] pl-[9px]")
                    .child(div("min-w-[16px] h-[16px] mr-[8px] bg-[url('/icon_widgetsearch.png')]"))
                    .child(
                        input("friends/search", "flex-1 min-w-0 h-[24px] text-text-friend-search")
                            .placeholder(t("search-friend-placeholder"))
                            .hint_color("text-friend-search")
                            .title(t("search-friend-placeholder")),
                    )
                    .child(div(step).class("bg-[url('/channel/search_pre.png')]"))
                    .child(div(step).class("bg-[url('/channel/search_next.png')]")),
            ),
        )
        .child(if is_recent {
            let opened = |name: &String| name.to_lowercase().contains(&query);
            // Only the first one has a function so far.
            let tabs = [("friend-verification", "im/FriendverifyDefault.png"), ("system-message", "im/SysmsgDefault.png"), ("stranger-greetings", "im/GreetDefault.png")];
            div(list).key("recent").children(tabs.into_iter().filter(|(key, _)| opened(&t(key))).map(|(key, icon)| recent_tab(app, key, icon)))
        } else {
            div(list).key("friends").child(div("flex-1").children(groups.into_iter().map(|group| group_tab(app, group, &friends))))
        })
        .child(
            div("flex shrink-0 items-center justify-center min-h-[40px] bg-bottom-bar border-t border-t-bottom-bar-border").child(
                div("flex gap-[5px] items-center justify-between min-w-[230px] max-w-full")
                    .child(button("im/add_group.png", "create-friend-group").click(|app, _| app.open(Popup::CreateFriendGroup)))
                    .child(button("im/add_friend.png", "apply-friend").click(|app, _| app.open(Popup::SearchUser))),
            ),
        )
}

/// What came in lately. Those without a window yet are gray.
fn recent_tab(app: &App, key: &'static str, icon: &'static str) -> El {
    let is_ready = key == "friend-verification";
    let place = format!("recent-{key}");
    div("friend-item flex shrink-0 gap-[10px] items-center h-[54px] pl-[4px] mr-[2px]")
        .key(key)
        .class_if(app.selected == place, "selected")
        .class_if(!is_ready, "disabled")
        .child(image(icon, "shrink-0 w-[42px] h-[42px]"))
        .child(div("h-[40px] truncate font-bold").class_if(is_ready, "text-text-friend-name").text(t(key)))
        .click(move |app, _| app.select(&place))
        .double_click(|app, _| app.open(Popup::FriendVerification))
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
    div("")
        .key(key.clone())
        .child(
            div("friend-item flex gap-[6px] items-center h-[26px] pl-[5px] mr-[2px]")
                .class_if(app.selected == key, "selected")
                .child(div("min-w-[14px] min-h-[14px] bg-[url('/channel/channelIcon.png')] bg-no-repeat").class(if is_expanded { "bg-position-[-14px_0]" } else { "bg-position-[0_0]" }))
                .child(div("truncate text-text-color-secondary").text(group.name()))
                .child(div("text-text-color-secondary").text(count))
                .click(move |app, _| {
                    app.select(&key);
                    app.toggle_collapsed(&key);
                })
                .menu(move |app, event| {
                    let items = Items::default()
                        .add_if(own.is_some(), item("rename-friend-group", move |app, _| app.open(Popup::EditFriendGroupName(own.unwrap_or(0)))))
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
    div("friend-item relative flex gap-[10px] items-center justify-start h-[54px] pl-[4px] mr-[2px]")
        .key(id)
        .class_if(app.selected == key, "selected")
        .child(
            div("friend-avatar")
                .class_if(!is_shown_online, "offline")
                .child(image(user.avatar.clone(), "avatar w-[40px] h-[40px]"))
                .when(is_shown_online && user.status != Status::Online, |el| {
                    el.child(div("absolute right-px bottom-px z-2 w-[13px] h-[13px] bg-[url('/user_state.png')] bg-no-repeat").bg_pos(-13.0 * user.status.column(), 0.0))
                }),
        )
        .child(
            div("flex flex-col justify-between h-[40px] overflow-hidden")
                .child(
                    div("flex gap-[2px] items-center")
                        .when(user.vip > 0, |el| el.child(vip_icon(user.vip)))
                        .child(div("truncate font-bold").class(if user.vip > 0 { "text-text-vip-name" } else { "text-text-friend-name" }).text(name))
                        .child(level_icon(user, false))
                        .child(badge_list(user, 5)),
                )
                .child(match server {
                    _ if friend.relation == Relation::Pending => div(line).text(format!("({})", t("pending"))),
                    Some(server) => {
                        let server_id = server.id;
                        div("flex gap-[2px] items-center cursor-pointer")
                            .child(div("w-[16px] h-[18px] bg-[url('/mylocation.png')] bg-no-repeat bg-center"))
                            .child(div("min-h-[18px] truncate leading-[18px] text-text-friend-server").text(server.name.clone()))
                            .click(move |app, _| {
                                app.join_server(server_id);
                                app.select(&format!("friend-{id}"));
                            })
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
                app.store.move_friend(id, group);
            })
        })
        .collect();
    let permissions = vec![planned("hide-online-to-friend"), planned("notify-friend-online")];
    let server = friend.server.filter(|_| is_friend && app.store.server != friend.server);
    let current = app.store.server;
    let is_grouped = !is_stranger && !friend.is_blocked;
    Items::default()
        .add(item("direct-message", move |app, _| app.open(Popup::DirectMessage(id))))
        .add_if(is_friend, planned("start-temporary-chat"))
        .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
        .add_if(!is_friend, item("add-friend", move |app, _| app.open(Popup::ApplyFriend(id))))
        .add_if(is_friend, item("edit-note", move |app, _| app.open(Popup::EditFriendNote(id))))
        .add(separator())
        .add_if(is_friend, item("join-friend-server", move |app, _| app.join_server(server.unwrap_or_default())).disabled(server.is_none()))
        .add_if(
            is_friend && !friend.is_blocked,
            item("invite-friend-to-current-server", move |app, _| app.open(Popup::invite_friends(app, current.unwrap_or_default(), vec![id], |_| {}))).disabled(current.is_none()),
        )
        .add(separator())
        .add_if(is_friend, submenu("permission-setting", permissions).disabled(true))
        .add_if(is_grouped && !groups.is_empty(), submenu("edit-friend-friend-group", groups))
        .add_if(is_grouped && friend.group.is_some(), item("remove-from-friend-group", move |app, _| app.store.move_friend(id, None)))
        .add(item(if friend.is_blocked { "unblock" } else { "block" }, move |app, _| app.open(Popup::block_user(app, id))))
        .add_if(is_friend, item("delete-friend", move |app, _| app.open(Popup::delete_friend(app, id))))
        .add_if(friend.relation == Relation::Pending, item("delete-friend-application", move |app, _| app.open(Popup::delete_friend_application(id))))
        .build()
}

fn content(app: &App) -> El {
    let last = app.store.activities.len().saturating_sub(1);
    div("flex flex-1 flex-col min-w-0 min-h-0")
        .child(div("flex shrink-0 items-center h-[29px] pl-[10px] bg-friend-activity-title").text(t("friend-activity")))
        .child(
            div("flex flex-1 flex-col min-w-0 min-h-0 pl-[5px] overflow-y-auto [scrollbar-gutter:stable]")
                .children(app.store.activities.iter().enumerate().map(|(index, item)| activity(item).class_if(index < last, "border-b border-b-friend-activity-line border-dotted"))),
        )
        .child(div("h-[40px] min-h-[40px] bg-bottom-bar border-t border-t-bottom-bar-border"))
}

fn activity(activity: &Activity) -> El {
    let user = &activity.user;
    let id = user.id;
    div("flex shrink-0 gap-[10px] pt-[9px] pr-[8px] pb-[6px] pl-[10px] leading-[16px]").child(image(user.avatar.clone(), "shrink-0 w-[30px] h-[30px]")).child(
        div("flex flex-1 flex-col gap-[2px] min-w-0")
            .child(
                div("flex gap-[3px] items-center h-[16px]")
                    .when(user.vip > 0, |el| el.child(vip_icon(user.vip)))
                    .child(div("truncate text-text-username cursor-pointer hover:underline").text(user.name.clone()).click(move |app, _| app.open(Popup::UserInfo(id))))
                    .child(div("shrink-0 ml-auto text-text-color-quinary").text(time::ago(activity.at))),
            )
            .child(div("min-h-[16px] text-text-color-quaternary select-text").text(activity.content.clone())),
    )
}
