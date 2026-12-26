//! Voice-group page: channel tree and members on the left, announcement, messages and controls on the right.

use eframe::egui::{Color32, CornerRadius, Mesh, Rect, Stroke, StrokeKind, pos2, vec2};

use super::{
    emoji::{self, Tools},
    friends, home, markdown,
    menu::{self, CardKind, Items, Menu, item, separator, show_card, submenu},
    messages, open_url,
    widgets::{badge_list, level_icon, permission_icon, radio, vip_icon},
};
use crate::{
    app::{App, Window},
    data::{Channel, Id, Member, Visibility, VoiceMode, permission::*, time},
    dom::{El, Event, div, image, textarea},
    i18n::{t, tf},
    popups::Popup,
    text::rich,
    theme,
};

pub fn view(app: &App, window: &Window) -> El {
    div("flex flex-1 min-h-0")
        .child(
            div("flex flex-col shrink-0 min-w-[280px] min-h-0 bg-sidebar")
                .w(friends::sidebar_width(window, "server-sidebar"))
                .child(server_card(app))
                .child(status_line(app))
                .children(queue(app, window))
                .children(tree(app, window)),
        )
        .child(friends::resize_handle("server-sidebar"))
        .child(div("relative flex flex-1 flex-col min-w-[500px] min-h-0").child(center(app, window)).child(toolbar(app, window)))
}

// ---------------------------------------------------------------------------------------------------------------------
// Sidebar
// ---------------------------------------------------------------------------------------------------------------------

fn server_card(app: &App) -> El {
    let server = app.store.current_server();
    let id = server.id;
    let has_applications = server.permission >= SERVER_ADMIN && !app.store.member_applications.is_empty();
    let number = "flex items-center justify-start text-text-color-quaternary";
    div("relative flex gap-[5px] items-center shrink-0 p-[8px] border-b border-b-border")
        .child(
            div("relative w-[50px] h-[50px] cursor-pointer")
                .child(image(server.avatar.clone(), "w-[50px] h-[50px]"))
                .child(div("absolute top-[-1px] left-[-1px] z-1 w-[52px] h-[52px] bg-[url('/channel/server_logo_border.svg')] bg-no-repeat bg-cover"))
                .click(move |app, _| app.open(Popup::ServerSetting(id))),
        )
        .child(
            div("flex flex-1 flex-col gap-[10px] justify-between overflow-hidden")
                .child(
                    div("flex gap-[5px] items-center justify-start")
                        .when(server.is_verified, |el| {
                            el.child(div("min-w-[12px] min-h-[12px] bg-[url('/icon_verify.svg')] bg-no-repeat").title(t("official-verified-server")))
                        })
                        .child(div("line-clamp-2 text-text-color-quaternary").text(server.name.clone())),
                )
                .child(
                    div("flex gap-[5px] items-center justify-start")
                        .child(
                            div(number)
                                .class("min-w-[75px]")
                                .child(div("min-w-[12px] min-h-[12px] mr-[2px] bg-no-repeat bg-[url('/channel/ID.svg')]"))
                                .text(server.display_id.clone()),
                        )
                        .child(
                            div(number)
                                .class("min-w-[55px]")
                                .child(div("min-w-[12px] min-h-[12px] mr-[2px] bg-no-repeat bg-[url('/channel/member.svg')]"))
                                .text(app.store.online_count().to_string()),
                        )
                        .child(
                            div("flex flex-1 gap-[5px] items-center justify-end")
                                .child(
                                    div("min-w-[20px] min-h-[16px] cursor-pointer bg-[url('/channel/icon_invite_friend.svg')] bg-no-repeat bg-[position:0_0] hover:bg-[position:-20px_0] active:bg-[position:-40px_0]")
                                        .click(move |app, _| app.open(Popup::InviteFriend(id))),
                                )
                                .child(div("min-w-[2px] min-h-[16px] bg-[url('/icon_v_split.svg')] bg-no-repeat"))
                                .child(
                                    div("relative min-w-[24px] min-h-[16px] cursor-pointer bg-[url('/channel/icon_group_option.svg')] bg-no-repeat bg-[position:0_0] hover:bg-[position:-24px_0] active:bg-[position:-48px_0]")
                                        .child(
                                            div("absolute top-0 left-0 w-[24px] h-[24px] bg-[url('/icon_notice_overlay.svg')] bg-no-repeat bg-cover")
                                                .class(if has_applications { "bg-[position:-24px_0]" } else { "bg-[position:0_0]" }),
                                        )
                                        .click(|app, event| {
                                            let items = server_menu(app);
                                            app.win().menu = Some(Menu::below(event, items));
                                        }),
                                ),
                        ),
                ),
        )
}

fn server_menu(app: &App) -> Vec<menu::Item> {
    let server = app.store.current_server();
    let id = server.id;
    let user = app.store.user.id;
    Items::default()
        .add_if(server.permission < MEMBER, item("apply-member", move |app, _| app.open(Popup::ApplyMember(id))).icon("channel/icon_memberapply.svg"))
        .add_if(server.permission >= SERVER_ADMIN, item("member-management", move |app, _| app.open(Popup::ServerSetting(id))).icon("channel/icon_membermgr.svg"))
        .add(separator())
        .add_if(server.permission >= MEMBER, item("edit-nickname", move |app, _| app.open(Popup::EditNickname(user))).icon("channel/icon_editGroupcard.svg"))
        .add(item("locate-me", |app, _| app.locate_me()).icon("channel/icon_locateme.svg"))
        .add(separator())
        .add(item("report", |_, event| open_url(&event.ctx, "https://ricecall.com/report?type=server")).icon("channel/icon_report.svg"))
        .add(
            item(if server.is_favorite { "unfavorite" } else { "favorite" }, move |app, _| home::toggle_favorite(app, id))
                .icon(if server.is_favorite { "channel/icon_uncollect.svg" } else { "channel/icon_collect.svg" }),
        )
        .build()
}

fn status_line(app: &App) -> El {
    let latency = app.store.latency;
    let column = 4 - (latency / 50).min(4);
    div("flex items-center shrink-0 w-full h-[35px]")
        .child(
            div("relative min-w-[20px] min-h-[20px] ml-[8px] bg-[url('/channel/NetworkStatus.svg')] bg-no-repeat")
                .bg_pos(-20.0 * column as f32, 0.0)
                .title(format!("{}\n{}", tf("latency", &[&latency.to_string()]), tf("audio-latency", &["-"]))),
        )
        .child(div("ml-[3px] truncate text-[14px] text-text-color-quinary").text(channel_name(&app.store.current_channel())))
}

pub fn channel_name(channel: &Channel) -> String {
    if channel.is_lobby { t("lobby") } else { channel.name.clone() }
}

const LABEL: &str = "shrink-0 px-[10px] py-[5px] text-text-color-senary";

fn queue(app: &App, window: &Window) -> Vec<El> {
    if app.store.current_channel().voice_mode != VoiceMode::Queue {
        return Vec::new();
    }
    let height = window.get("queue-height").max(120) as f32;
    let rows = app.store.queue.iter().enumerate().filter_map(|(place, id)| Some(queue_tab(app, app.store.member(*id)?, place)));
    vec![
        div(LABEL).text(t("mic-order")),
        div("flex shrink-0 flex-col min-w-0 overflow-y-auto").h(height).child(div("flex flex-col").children(rows)),
        div("shrink-0 min-h-[8px] cursor-ns-resize bg-[url('/channel/chn_tree_split.svg')] bg-no-repeat bg-[position:50%_0]").drag(|app, event| {
            // The list starts under the title bar, the card, the status line and its label.
            let top = event.rect.top() - app.win().get("queue-height").max(120) as f32;
            app.win().set("queue-height", (event.pos.y - top).clamp(120.0, 400.0) as i64);
        }),
    ]
}

fn queue_tab(app: &App, member: &Member, place: usize) -> El {
    let id = member.user.id;
    let key = format!("queue-{id}");
    div("relative flex gap-[2px] items-center h-[25px] py-[2px] pr-[20px] mr-[5px] pl-[10px]")
        .key(id)
        .class(if app.selected == key { "bg-selected" } else { "hover:bg-hover" })
        .child(voice_icon(member))
        .child(permission_icon(member.user.gender, member.permission))
        .child(div("text-text-color-quaternary").text(format!("{}.", place + 1)))
        .when(member.user.vip > 0, |el| el.child(vip_icon(member.user.vip)))
        .child(div("truncate").class(name_color(member)).text(member.display_name()))
        .child(badge_list(&member.user, 5))
        .when(place == 0, |el| {
            let left = 180 - (app.now as i64 % 180);
            el.child(div("flex items-center px-[3px] ml-auto text-text-color-quaternary bg-notification-toaster-background border border-notification-toaster-border rounded-[3px]").text(format!("{left}s")))
        })
        .click(move |app, _| app.select(&key))
        .double_click(move |app, _| app.message_to(id))
        .hover(show_card(CardKind::Member(id)))
        .menu(move |app, event| {
            let items = queue_menu(app, id, place);
            app.win().menu = Some(Menu::at_pointer(event, items));
        })
}

fn tree(app: &App, window: &Window) -> Vec<El> {
    let is_current = window.is("tree-current");
    let current = app.store.current_channel();
    let rows: Vec<El> = if is_current {
        vec![channel_tab(app, &current, false)]
    } else {
        app.store.channels.iter().filter(|channel| channel.category.is_none()).map(|channel| channel_tab(app, channel, false)).collect()
    };
    let tab = |is_selected: bool, icon: &'static str, label: &str, value: i64| {
        div("relative z-1 flex items-center justify-center p-[8px] text-center cursor-pointer")
            .class(if is_selected { "text-text-color-quaternary -translate-y-px" } else { "text-text-color-quinary" })
            .child(div("w-[18px] h-[18px] mr-[4px] bg-no-repeat").class(icon).class(if is_selected { "bg-[position:0_-18px]" } else { "bg-[position:0_0]" }))
            .text(t(label))
            .when(is_selected, |el| {
                el.child(div("absolute top-[-15px] left-0 right-0 flex justify-center").child(div("w-[70px] h-[20px] bg-[url('/channel/switch_arrow.svg')] bg-no-repeat")))
            })
            .click(move |app, _| app.win().set("tree-current", value))
    };
    vec![
        div(LABEL).text(t(if is_current { "current-channel" } else { "all-channel" })),
        div("flex flex-1 flex-col min-w-0 min-h-0 overflow-y-auto").key("tree").child(div("flex flex-col").children(rows)).menu(|app, event| {
            let items = tree_menu(app);
            app.win().menu = Some(Menu::at_pointer(event, items));
        }),
        div("shrink-0 min-h-[1px] bg-[url('/channel/spliter_SpecialMenu.svg')] bg-no-repeat bg-[position:50%_0]"),
        div("relative flex shrink-0 items-center justify-center")
            .child(tab(is_current, "bg-[url('/channel/rdb_cur_channel.svg')]", "current-channel", 1))
            .child(tab(!is_current, "bg-[url('/channel/rdb_all_channel.svg')]", "all-channel", 0)),
    ]
}

/// A channel or category with its members and, for a category, its channels.
fn channel_tab(app: &App, channel: &Channel, is_inside: bool) -> El {
    let id = channel.id;
    let key = format!("channel-{id}");
    let is_expanded = !app.collapsed.contains(&key);
    let mut members: Vec<&Member> = app.store.members_in(id).collect();
    members.sort_by_key(|member| std::cmp::Reverse(member.permission));
    let has_user = app.store.channel == id;
    let is_readonly = channel.visibility == Visibility::Readonly;
    // Column and row of the plus and the minus in `channelIcon.svg`.
    let (plus, minus) = match channel.visibility {
        _ if channel.is_lobby => ((4, 0), (4, 1)),
        Visibility::Public => ((0, 0), (1, 0)),
        Visibility::Member => ((0, 1), (1, 1)),
        Visibility::Private => ((2, 0), (2, 1)),
        Visibility::Readonly => ((3, 0), (3, 1)),
    };
    let (column, row) = if is_expanded { minus } else { plus };
    let limit = if channel.user_limit > 0 { format!("/{}", channel.user_limit) } else { String::new() };
    let (fold_key, select_key) = (key.clone(), key.clone());
    let ids: Vec<Id> = members.iter().map(|member| member.user.id).filter(|member| *member != app.store.user.id).collect();

    let row = div("relative flex gap-[2px] items-center h-[25px] py-[2px] pr-[20px] mr-[5px]")
        .class(if is_inside { "pl-[25px]" } else { "pl-[10px]" })
        .class(if app.selected == key { "bg-selected" } else { "hover:bg-hover" })
        .child(
            div("min-w-[14px] min-h-[14px] cursor-pointer bg-[url('/channel/channelIcon.svg')] bg-no-repeat")
                .bg_pos(-14.0 * column as f32, -14.0 * row as f32)
                .click(move |app, _| app.toggle_collapsed(&fold_key)),
        )
        .child(div("truncate").class(if channel.is_reception { "text-text-warning" } else { "text-text-color-secondary" }).text(channel_name(channel)))
        .when(!is_readonly, |el| el.child(div("text-text-muted").text(format!("({}{limit})", members.len()))))
        .when(!is_expanded && has_user, |el| el.child(div("absolute right-[2px] w-[15px] h-[15px] bg-[url('/mylocation.svg')] bg-no-repeat bg-cover")))
        .click(move |app, _| app.select(&select_key))
        .double_click(move |app, _| join_channel(app, id))
        .drag(move |app, _| {
            if app.dragged.is_empty() {
                app.dragged = ids;
            }
        })
        .drop(move |app, _| drop_members(app, id))
        .menu(move |app, event| {
            let items = channel_menu(app, id);
            app.win().menu = Some(Menu::at_pointer(event, items));
        });
    div("flex flex-col").key(id).child(row).when(is_expanded, |el| {
        el.children(members.into_iter().map(|member| member_tab(app, member)))
            .children(app.store.channels.iter().filter(|inner| inner.category == Some(id)).map(|inner| channel_tab(app, inner, true)))
    })
}

/// Enters a channel; private ones ask for their password first.
pub fn join_channel(app: &mut App, id: Id) {
    let level = app.store.current_server().permission;
    match app.store.channel_by_id(id).map(|channel| channel.visibility) {
        Some(Visibility::Private) if level < CHANNEL_MOD => app.open(Popup::ChannelPassword(id)),
        Some(Visibility::Member) if level < MEMBER => {}
        _ => {
            let user = app.store.user.id;
            app.store.move_member(user, id);
        }
    }
}

fn drop_members(app: &mut App, channel: Id) {
    for id in std::mem::take(&mut app.dragged) {
        if Rights::over(app, id).can_move {
            app.store.move_member(id, channel);
        }
    }
}

fn voice_icon(member: &Member) -> El {
    let column = if member.is_voice_muted {
        1
    } else if member.is_speaking {
        2
    } else {
        3
    };
    div("min-w-[12px] min-h-[12px] bg-[url('/channel/audioState.svg')] bg-no-repeat").bg_pos(-12.0 * column as f32, 0.0)
}

fn name_color(member: &Member) -> &'static str {
    if member.user.vip > 0 {
        "text-text-vip-name"
    } else if member.nickname.is_some() {
        "text-text-nickname"
    } else {
        "text-text-color-quaternary"
    }
}

fn member_tab(app: &App, member: &Member) -> El {
    let id = member.user.id;
    let key = format!("user-{id}");
    let is_self = id == app.store.user.id;
    div("relative flex gap-[2px] items-center h-[25px] py-[2px] pr-[20px] mr-[5px] pl-[25px]")
        .key(("member", id))
        .class(if app.selected == key { "bg-selected" } else { "hover:bg-hover" })
        .child(div("min-w-[12px] min-h-[12px] bg-[url('/channel/audioState.svg')] bg-no-repeat").bg_pos(if member.is_text_muted { 0.0 } else { -36.0 }, 0.0))
        .child(voice_icon(member))
        .child(permission_icon(member.user.gender, member.permission))
        .when(member.user.vip > 0, |el| el.child(vip_icon(member.user.vip)))
        .child(div("truncate").class(name_color(member)).text(member.display_name()))
        .child(level_icon(&member.user, false))
        .child(badge_list(&member.user, 5))
        .when(is_self, |el| el.child(div("absolute right-[2px] w-[15px] h-[15px] bg-[url('/mylocation.svg')] bg-no-repeat bg-cover")))
        .click(move |app, _| app.select(&key))
        .double_click(move |app, _| app.message_to(id))
        .hover(show_card(CardKind::Member(id)))
        .drag(move |app, _| {
            if app.dragged.is_empty() {
                app.dragged = vec![id];
            }
        })
        .drop(|app, _| app.dragged.clear())
        .menu(move |app, event| {
            let items = member_menu(app, id);
            app.win().menu = Some(Menu::at_pointer(event, items));
        })
}

/// What the user may do to another member; `hooks/context-menus` of the App decides the same way.
pub struct Rights {
    pub is_self: bool,
    pub is_in_same_channel: bool,
    pub can_move: bool,
    pub can_mute: bool,
    pub can_kick_from_channel: bool,
    pub can_kick_from_server: bool,
    pub can_edit_nickname: bool,
    pub can_invite: bool,
    pub can_manage: bool,
    pub is_moderator: bool,
}

impl Rights {
    pub fn over(app: &App, id: Id) -> Self {
        let own = app.store.current_server().permission;
        let member = app.store.member(id);
        let level = member.map_or(GUEST, |member| member.permission);
        let channel = member.and_then(|member| member.channel);
        let is_self = id == app.store.user.id;
        let is_lower = level < own;
        let is_in_lobby = channel.and_then(|id| app.store.channel_by_id(id)).is_some_and(|channel| channel.is_lobby);
        let is_in_same_channel = channel == Some(app.store.channel);
        let is_moderator = own >= CHANNEL_MOD;
        Self {
            is_self,
            is_in_same_channel,
            can_move: !is_self && level <= own && is_moderator,
            can_mute: !is_self && is_lower && is_moderator,
            can_kick_from_channel: !is_self && is_lower && !is_in_lobby && is_moderator && channel.is_some(),
            can_kick_from_server: !is_self && is_lower && own >= SERVER_ADMIN,
            can_edit_nickname: (is_self || (own >= SERVER_ADMIN && is_lower)) && level >= MEMBER,
            can_invite: !is_self && level < MEMBER && own >= SERVER_ADMIN,
            can_manage: !is_self && is_lower && level >= MEMBER && is_moderator,
            is_moderator,
        }
    }
}

/// The submenu with which a member becomes a moderator or administrator, or stops being a member.
pub fn member_management(app: &App, id: Id) -> menu::Item {
    let own = app.store.current_server().permission;
    let member = app.store.member(id);
    let level = member.map_or(GUEST, |member| member.permission);
    let is_in_category = member.and_then(|m| m.channel).and_then(|id| app.store.channel_by_id(id)).is_some_and(|channel| channel.category.is_some());
    let change = |set: &'static str, unset: &'static str, wanted: u8| {
        let is_set = level >= wanted;
        item(if is_set { unset } else { set }, move |app, _| {
            if let Some(member) = app.store.member_mut(id) {
                member.permission = if is_set { MEMBER } else { wanted };
            }
        })
    };
    let items = Items::default()
        .add_if(own >= SERVER_ADMIN && (MEMBER..SERVER_OWNER).contains(&level), item("terminate-member", move |app, _| app.open(Popup::terminate_member(app, id))))
        .add_if(is_in_category && own >= CHANNEL_ADMIN && level < CHANNEL_ADMIN, change("set-channel-mod", "unset-channel-mod", CHANNEL_MOD))
        .add_if(own >= SERVER_ADMIN && level < SERVER_ADMIN, change("set-channel-admin", "unset-channel-admin", CHANNEL_ADMIN))
        .add_if(own >= SERVER_OWNER && level < SERVER_OWNER, change("set-server-admin", "unset-server-admin", SERVER_ADMIN))
        .build();
    submenu("member-management", items)
}

fn member_menu(app: &App, id: Id) -> Vec<menu::Item> {
    let channel = app.store.member(id).and_then(|member| member.channel).unwrap_or(0);
    let is_queue = app.store.channel_by_id(channel).is_some_and(|channel| channel.voice_mode == VoiceMode::Queue);
    let rights = Rights::over(app, id);
    let items = Items::default()
        .add_if(!rights.is_self && !rights.is_in_same_channel, item("join-user-channel", move |app, _| join_channel(app, channel)))
        .add_if(!rights.is_self && is_queue && rights.is_moderator, item("add-to-queue", move |app, _| app.store.queue.push(id)).disabled(app.store.queue.contains(&id)));
    person_items(app, id, items, rights.can_move && !rights.is_in_same_channel)
}

fn queue_menu(app: &App, id: Id, place: usize) -> Vec<menu::Item> {
    let is_moderator = Rights::over(app, id).is_moderator;
    let last = app.store.queue.len().saturating_sub(1);
    let items = Items::default()
        .add_if(place == 0 && is_moderator, item("increase-queue-time", |_, _| {}))
        .add_if(place > 1 && is_moderator, item("move-up-queue", move |app, _| app.store.queue.swap(place, place - 1)))
        .add_if(place > 0 && place < last && is_moderator, item("move-down-queue", move |app, _| app.store.queue.swap(place, place + 1)))
        .add_if(is_moderator, item("remove-from-queue", move |app, _| app.store.queue.retain(|member| *member != id)))
        .add_if(is_moderator, item("clear-queue", |app, _| app.store.queue.truncate(1)))
        .add(separator());
    person_items(app, id, items, false)
}

/// The items about a person that the member and the queue menu share.
fn person_items(app: &App, id: Id, items: Items, can_move: bool) -> Vec<menu::Item> {
    let rights = Rights::over(app, id);
    let member = app.store.member(id);
    let (is_voice_muted, is_text_muted) = member.map_or((false, false), |member| (member.is_voice_muted, member.is_text_muted));
    let is_friend = app.store.friend(id).is_some_and(|friend| friend.relation == crate::data::Relation::Friend);
    let is_muted = app.muted.contains(&id);
    let own = app.store.current_server().permission;
    let server = app.store.current_server().id;
    let change = move |app: &mut App, change: fn(&mut Member)| {
        if let Some(member) = app.store.member_mut(id) {
            change(member);
        }
    };
    items
        .add_if(!rights.is_self, item("direct-message", move |app, _| app.open(Popup::DirectMessage(id))))
        .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
        .add_if(!rights.is_self && !is_friend, item("add-friend", move |app, _| app.open(Popup::ApplyFriend(id))))
        .add_if(
            !rights.is_self,
            item(if is_muted { "unmute" } else { "mute" }, move |app, _| {
                if !app.muted.remove(&id) {
                    app.muted.insert(id);
                }
            }),
        )
        .add_if(rights.can_edit_nickname, item("edit-nickname", move |app, _| app.open(Popup::EditNickname(id))))
        .add(separator())
        .add_if(can_move, item("move-to-channel", move |app, _| app.store.move_member(id, app.store.channel)))
        .add(separator())
        .add_if(rights.can_mute, item(if is_voice_muted { "unforbid-voice" } else { "forbid-voice" }, move |app, _| change(app, |m| m.is_voice_muted = !m.is_voice_muted)))
        .add_if(rights.can_mute, item(if is_text_muted { "unforbid-text" } else { "forbid-text" }, move |app, _| change(app, |m| m.is_text_muted = !m.is_text_muted)))
        .add_if(rights.can_kick_from_channel, item("kick-channel", move |app, _| app.open(Popup::KickFromChannel(id))))
        .add_if(rights.can_kick_from_server, item("kick-server", move |app, _| app.open(Popup::KickFromServer(id))))
        .add_if(rights.can_kick_from_server, item("block", move |app, _| app.open(Popup::BlockMember(id))))
        .add(separator())
        .add_if(rights.is_self && (MEMBER..SERVER_OWNER).contains(&own), item("terminate-self-membership", move |app, _| app.open(Popup::terminate_self(server))))
        .add_if(rights.can_invite, item("invite-to-be-member", move |app, _| app.open(Popup::InviteMember(id))))
        .add_if(rights.can_manage, member_management(app, id))
        .build()
}

fn channel_menu(app: &App, id: Id) -> Vec<menu::Item> {
    let Some(channel) = app.store.channel_by_id(id) else { return Vec::new() };
    let own = app.store.current_server().permission;
    let is_current = app.store.channel == id;
    let parent = channel.category.unwrap_or(id);
    let others: Vec<Id> = app.store.members_in(id).map(|member| member.user.id).filter(|member| *member != app.store.user.id).collect();
    let needed = if channel.category.is_some() { CHANNEL_ADMIN } else { SERVER_ADMIN };
    let is_closed = channel.visibility == Visibility::Readonly;
    Items::default()
        .add_if(!is_current, item("join-channel", move |app, _| join_channel(app, id)).disabled(is_closed))
        .add(item("view-or-edit", move |app, _| app.open(Popup::ChannelSetting(id))))
        .add(separator())
        .add_if(own >= SERVER_ADMIN, item("create-channel", |app, _| app.open(Popup::CreateChannel(None))))
        .add_if(!channel.is_lobby && own >= CHANNEL_ADMIN, item("create-sub-channel", move |app, _| app.open(Popup::CreateChannel(Some(parent)))))
        .add_if(!channel.is_lobby && own >= needed, item("delete-channel", move |app, _| app.open(Popup::delete_channel(app, id))))
        .add(separator())
        .add_if(own >= CHANNEL_MOD, item("broadcast", move |app, _| app.open(Popup::ServerBroadcast(id))))
        .add(separator())
        .add_if(
            !is_current && own >= CHANNEL_MOD && !others.is_empty(),
            item("move-all-user-to-channel", move |app, _| {
                for id in &others {
                    app.store.move_member(*id, app.store.channel);
                }
            }),
        )
        .add_if(own >= SERVER_ADMIN, item("edit-channel-order", |app, _| app.open(Popup::EditChannelOrder)))
        .add(separator())
        .add_if(
            !channel.is_reception && own >= SERVER_ADMIN,
            item("set-reception-lobby", move |app, _| {
                for channel in &mut app.store.channels {
                    channel.is_reception = channel.id == id;
                }
            })
            .disabled(is_closed || channel.visibility == Visibility::Private),
        )
        .build()
}

fn tree_menu(app: &App) -> Vec<menu::Item> {
    let is_admin = app.store.current_server().permission >= SERVER_ADMIN;
    let channel = app.store.channel;
    Items::default()
        .add_if(is_admin, item("create-channel", |app, _| app.open(Popup::CreateChannel(None))))
        .add(separator())
        .add_if(is_admin, item("broadcast", move |app, _| app.open(Popup::ServerBroadcast(channel))))
        .add(separator())
        .add_if(is_admin, item("edit-channel-order", |app, _| app.open(Popup::EditChannelOrder)))
        .build()
}

// ---------------------------------------------------------------------------------------------------------------------
// Announcement and messages
// ---------------------------------------------------------------------------------------------------------------------

fn center(app: &App, window: &Window) -> El {
    let has_announcement = !window.is("announcement-hidden");
    // 0 announcement over the messages, 1 beside them, 2 chosen by the App: over them, unless there is a show.
    let is_beside = app.settings.get("channelUIMode") == 1;
    let channel = app.store.current_channel();
    let announcement = div("p-[10px] overflow-y-auto").child(markdown::view(&channel.announcement)).key(("announcement", channel.id)).menu(|app, event| {
        let items = Items::default().add(item("close-announcement", |app, _| app.win().set("announcement-hidden", 1))).build();
        app.win().menu = Some(Menu::at_pointer(event, items));
    });
    // Both sides start with these shares of the page and can be dragged.
    let area = if is_beside {
        match window.get("announcement-width") {
            0 => announcement.class("w-full min-w-[200px] h-full"),
            width => announcement.class("shrink min-w-[200px] h-full").w(width as f32),
        }
    } else {
        match window.get("announcement-height") {
            0 => announcement.class("w-full h-full min-h-[60px]"),
            height => announcement.class("w-full shrink min-h-[60px]").h(height as f32),
        }
    };
    let handle = if is_beside {
        div("resize-handle").drag(|app, event| {
            let left = friends::sidebar_width(app.win(), "server-sidebar") + 1.0;
            app.win().set("announcement-width", (event.pos.x - left).max(200.0) as i64);
        })
    } else {
        div("resize-handle-vertical").drag(|app, event| app.win().set("announcement-height", (event.pos.y - 40.0).max(60.0) as i64))
    };
    div("flex flex-1 min-h-0")
        .class(if is_beside { "flex-row" } else { "flex-col" })
        .when(has_announcement, |el| el.child(area).child(handle))
        .child(
            div("flex flex-[5] flex-col min-w-[260px] min-h-[200px] overflow-hidden bg-background-secondary")
                .child(
                    div("flex flex-1 flex-col min-h-0 px-[10px] pt-[10px] overflow-y-scroll")
                        .key("messages")
                        .stick_to_bottom()
                        .child(messages::view(app.store.messages.iter(), true))
                        .child(div("shrink-0 min-h-[10px]"))
                        .menu(|app, event| {
                            let is_hidden = app.win().is("announcement-hidden");
                            let items = Items::default()
                                .add(item("clean-up-message", |app, _| {
                                    app.store.messages.clear();
                                    app.store.action_message = None;
                                }))
                                .add(item("channel-event", |app, _| app.open(Popup::ChannelEvent)))
                                .add_if(is_hidden, item("open-announcement", |app, _| app.win().set("announcement-hidden", 0)))
                                .build();
                            app.win().menu = Some(Menu::at_pointer(event, items));
                        }),
                )
                .child(message_box(app)),
        )
        .child(widget_bar(window, has_announcement))
}

/// The bar that folds out at the top right: announcement, show and other widgets.
fn widget_bar(window: &Window, has_announcement: bool) -> El {
    let button = |icon: &'static str, label: &str, is_on: bool| {
        div("group flex gap-[5px] items-center px-[25px] py-[3px] cursor-pointer")
            .child(div("w-[12px] h-[12px] bg-no-repeat").class(icon).class(if is_on { "bg-[position:-24px_0]" } else { "bg-[position:0_0] group-hover:bg-[position:-12px_0]" }))
            .child(div("text-[12px] whitespace-nowrap").class(if is_on { "font-bold text-text-color" } else { "text-text-color-secondary" }).text(t(label)))
    };
    let line = || div("w-[2px] h-[16px] bg-[url('/channel/widgetbar_spliter.svg')] bg-no-repeat bg-center");
    if !window.is("widgets") {
        return div("group absolute top-0 right-[15px] z-1 flex cursor-pointer bg-background rounded-b-[5px] shadow-box-shadow")
            .child(div("w-[20px] h-[16px] bg-[url('/channel/widgetBar_Stretch.svg')] bg-no-repeat bg-[position:0_0] group-hover:bg-[position:-20px_0]"))
            .click(|app, _| app.win().set("widgets", 1));
    }
    div("absolute top-0 right-[10px] z-1 flex gap-[5px] items-center bg-background rounded-b-[5px] shadow-box-shadow")
        .child(button("bg-[url('/channel/widgetbar_bullet.svg')]", "announcement", has_announcement).click(|app, _| {
            app.win().toggle("announcement-hidden");
            app.win().set("widgets", 0);
        }))
        .child(line())
        .child(button("bg-[url('/channel/widgetbar_rcshow.svg')]", "send-flower", false))
        .child(line())
        .child(button("bg-[url('/channel/widgetbar_more.svg')]", "more", false).click(|app, _| {
            app.win().set("widgets", 0);
            app.open(Popup::ServerApp);
        }))
        .outside(|app, _| app.win().set("widgets", 0))
}

fn message_box(app: &App) -> El {
    let length = rich::length(app.inputs.get("message"));
    let max = app.store.text_max();
    let is_too_long = length > max;
    div("relative flex shrink-0 h-[70px] px-[10px] pb-[10px]")
        .when(app.store.action_message.is_some(), |el| {
            el.child(
                div("absolute bottom-[80px] left-[10px] right-[10px] flex justify-center min-h-[25px] p-[3px] bg-notification-toaster-background border border-notification-toaster-border rounded-[2px]")
                    .child(div("flex flex-1").children(app.store.action_message.as_ref().map(messages::notice)))
                    .child(
                        div("w-[18px] min-w-[18px] h-[18px] cursor-pointer bg-[url('/loading_close.svg')] bg-[position:0_0] bg-cover hover:bg-[position:-18px_0] active:bg-[position:-36px_0]")
                            .click(|app, _| app.store.action_message = None),
                    ),
            )
        })
        .child(
            div("flex flex-1 flex-row gap-[5px] justify-start max-w-full p-[5px] bg-background border rounded-[5px] shadow-input-inset")
                .class(if is_too_long { "border-text-warning" } else { "border-border" })
                .child(emoji::button(true, Tools::Font, "message"))
                .child(textarea("message", "flex-1 h-full text-[13px] leading-[1.5] break-all").styled().enter(move |app, _| {
                    let chars = app.inputs.rich("message");
                    if !is_too_long && !chars.is_empty() && app.store.may_write(time::now()) {
                        app.store.send_channel_message(&rich::to_html(&chars));
                        app.inputs.set("message", "");
                    }
                })),
        )
        .when(length + 100 >= max, |el| el.child(div("absolute right-[15px] bottom-[15px] text-[12px] text-text-color-senary").text(format!("{length}/{max}"))))
}

// ---------------------------------------------------------------------------------------------------------------------
// Controls at the bottom
// ---------------------------------------------------------------------------------------------------------------------

fn toolbar(app: &App, window: &Window) -> El {
    let channel = app.store.current_channel();
    let is_moderator = app.store.current_server().permission >= CHANNEL_MOD;
    let is_mixing = window.is("mixing");
    let is_recording = window.is("recording");
    div("flex shrink-0 items-center justify-between w-full h-[55px] px-[10px] py-[4px] bg-[url('/channel/chn_toolbar_bg.svg')]")
        .child(div("flex gap-[10px] items-center justify-between").when(is_moderator, |el| {
            el.child(
                div("group relative flex gap-[5px] items-center p-[5px] text-text-color-quaternary text-center cursor-pointer rounded-[4px]")
                    .text(t(channel.voice_mode.key()))
                    .child(div("w-[8px] h-[8px] bg-[url('/channel/triangle.svg')] bg-no-repeat bg-[position:0_0] rotate-180 group-hover:bg-[position:-9px_0] group-active:bg-[position:-18px_0]"))
                    .click(|app, event| {
                        let items = voice_mode_menu(app);
                        app.win().menu = Some(Menu::over_pointer(event, items));
                    }),
            )
        }))
        .child(mic_button(app, window))
        .child(
            div("flex gap-[10px] items-center justify-between")
                .child(
                    div("flex items-center text-text-color-quaternary cursor-pointer")
                        .child(div("w-[18px] h-[18px] bg-[url('/channel/music_bkg.svg')] bg-no-repeat").class(if is_mixing { "bg-[position:-18px_0]" } else { "bg-[position:0_0]" }))
                        .text(t("mixing"))
                        .title(t(if is_mixing { "mixing-on" } else { "mixing-off" }))
                        .click(|app, _| app.win().toggle("mixing")),
                )
                .child(div("min-w-[2px] min-h-[16px] bg-[url('/icon_v_split.svg')] bg-no-repeat"))
                .child(
                    div("relative flex gap-[5px] items-center")
                        .child(volume(app, window, "micVolume", "mic-muted", "mic-volume-open", "bg-[url('/channel/Mic.svg')]", -16))
                        .child(
                            div("w-[8px] h-[8px] cursor-pointer bg-[url('/channel/triangle.svg')] bg-no-repeat bg-[position:0_0] rotate-180 hover:bg-[position:-9px_0] active:bg-[position:-18px_0]")
                                .click(|app, _| app.win().set("mic-mode", 1)),
                        )
                        .when(window.is("mic-mode"), |el| el.child(mic_mode_menu(app))),
                )
                .child(volume(app, window, "speakerVolume", "speaker-muted", "speaker-volume-open", "bg-[url('/channel/speaker.svg')]", -18))
                .child(
                    div("flex flex-row items-center")
                        .child(
                            div("relative w-[18px] h-[18px] cursor-pointer")
                                .when(is_recording, |el| el.child(div("absolute top-[-5px] left-[-5px] w-[28px] h-[28px] bg-[url('/channel/recorder_bg.svg')] bg-no-repeat")))
                                .child(div("absolute top-0 left-0 w-[18px] h-[18px] bg-[url('/channel/recorder.svg')] bg-no-repeat").class(if is_recording { "bg-[position:-18px_0]" } else { "bg-[position:0_0]" }))
                                .click(|app, _| {
                                    let now = app.now as i64;
                                    let window = app.win();
                                    window.toggle("recording");
                                    window.set("recording-since", now);
                                }),
                        )
                        .when(is_recording, |el| el.child(div("ml-[5px] text-text-color-quaternary").text(time::duration(app.now as i64 - window.get("recording-since"))))),
                ),
        )
}

fn voice_mode_menu(app: &App) -> Vec<menu::Item> {
    let channel = app.store.current_channel();
    let id = channel.id;
    let set = move |app: &mut App, mode: VoiceMode| {
        if let Some(channel) = app.store.channels.iter_mut().find(|channel| channel.id == id) {
            channel.voice_mode = mode;
        }
    };
    let choice = |mode: VoiceMode| item(mode.key(), move |app, _| set(app, mode)).checked(channel.voice_mode == mode);
    let queue = if channel.voice_mode == VoiceMode::Queue {
        submenu(
            "queue-speech",
            vec![
                item("forbid-queue", move |app, _| {
                    if let Some(channel) = app.store.channels.iter_mut().find(|channel| channel.id == id) {
                        channel.forbid_queue = !channel.forbid_queue;
                    }
                })
                .checked(channel.forbid_queue),
                item("control-queue", |app, _| app.main_window_mut().toggle("queue-controlled")).checked(app.main_window().is("queue-controlled")),
            ],
        )
    } else {
        choice(VoiceMode::Queue)
    };
    vec![choice(VoiceMode::Free), choice(VoiceMode::Admin), queue]
}

fn mic_button(app: &App, window: &Window) -> El {
    let channel = app.store.current_channel();
    let place = app.store.queue_position();
    let is_taken = place == Some(0);
    let is_queuing = place.is_some_and(|place| place > 0);
    let is_queue_mode = channel.voice_mode == VoiceMode::Queue;
    let is_moderator = app.store.current_server().permission >= CHANNEL_MOD;
    let has_menu = is_queue_mode && (is_moderator || place.is_some());
    let (background, arrow, color, label) = if is_taken {
        ("bg-[url('/channel/mic_state_speaking.svg')]", "bg-[position:-22px_0]", "text-status-mic-taken text-[14px]", "mic-taken")
    } else if is_queuing {
        ("bg-[url('/channel/mic_state_queuing.svg')]", "bg-[position:-11px_0]", "text-status-mic-queuing text-[14px]", "mic-queued")
    } else {
        ("bg-[url('/channel/mic_state_menu.svg')]", "bg-[position:0_0]", "text-status-mic-idle text-[17px]", "take-mic")
    };
    let icon = if is_taken {
        // The picture rises with the voice; this version pretends one.
        let level = ((app.now * 6.0).sin() * 3.0 + 4.0) as i32;
        div("min-w-[24px] min-h-[30px] bg-no-repeat bg-cover bg-[url('/channel/icon_speaking_vol.svg')]").bg_pos(-24.0 * level.clamp(0, 9) as f32, 0.0)
    } else {
        div("min-w-[24px] min-h-[30px] bg-no-repeat bg-cover bg-[url('/channel/icon_mic_state.svg')]").class(if is_queuing { "bg-[position:-24px_0]" } else { "bg-[position:0_0]" })
    };
    let hint = match place {
        None => String::new(),
        Some(0) if !app.settings.is("isVoiceActivated") && !app.is_speaking_key_pressed => tf("press-key-to-speak", &[app.settings.text("defaultSpeakingKey")]),
        Some(0) if window.is("mixing") => t("speaking-with-mix"),
        Some(0) if window.is("mic-muted") => t("mic-muted"),
        Some(0) => t("speaking"),
        Some(place) => tf("in-queue-position", &[&place.to_string()]),
    };
    div("flex items-center justify-between w-[154px] h-[50px] px-[10px] cursor-pointer bg-no-repeat bg-[position:0_2px] hover:bg-[position:-154px_2px] active:bg-[position:-308px_2px]")
        .class(background)
        .child(icon)
        .child(div("flex flex-col items-center").child(div(color).text(t(label))).child(div("text-[12px] text-text-muted").text(hint)))
        .child(div("min-w-[11px] min-h-[7px] bg-no-repeat").class(arrow).class_if(has_menu, "bg-[url('/channel/icon_mic_triangle.svg')]"))
        .click(move |app, event| {
            if !has_menu {
                app.store.toggle_mic();
                return;
            }
            let items = if place.is_some() {
                vec![item("untake-mic", |app, _| app.store.toggle_mic())]
            } else {
                vec![
                    item("take-mic-in-queue", |app, _| app.store.toggle_mic()),
                    separator(),
                    item("take-mic-directly", |app, _| {
                        let user = app.store.user.id;
                        app.store.queue.insert(0, user);
                    }),
                ]
            };
            app.win().menu = Some(Menu::mic(event, items));
        })
}

/// A speaker or microphone picture whose volume column opens while the pointer is over it.
fn volume(app: &App, window: &Window, setting: &'static str, muted: &'static str, open: &'static str, picture: &'static str, muted_x: i32) -> El {
    let value = app.settings.get(setting) as f32 / 100.0;
    let icon = || {
        div("relative w-[18px] h-[18px] cursor-pointer")
            .child(div("absolute top-0 left-0 w-[18px] h-[18px] bg-no-repeat").class(picture))
            .when(window.is(muted), |el| el.child(div("absolute top-0 left-0 w-[18px] h-[18px] bg-no-repeat").class(picture).bg_pos(muted_x as f32, 0.0)))
    };
    let slider = div("w-[14px] h-[120px] my-[10px] cursor-pointer").paint(move |painter, rect| paint_volume(painter, rect, value)).drag(move |app, event| {
        let place = ((event.rect.bottom() - 7.0 - event.pos.y) / (event.rect.height() - 14.0)).clamp(0.0, 1.0);
        app.settings.set(setting, (place * 100.0).round() as i64);
    });
    let show = move |app: &mut App, event: &Event| {
        if !app.win().is(open) {
            app.win().set(open, 1);
            event.ctx.request_repaint();
        }
    };
    div("relative").child(icon()).hover(show).when(window.is(open), |el| {
        el.child(
            div("absolute bottom-[-3px] left-[-3px] z-1000 flex flex-col items-center justify-end w-[24px] p-[3px] bg-background rounded-[3px] shadow-box-shadow")
                .child(slider)
                .child(icon().click(move |app, _| app.win().toggle(muted))),
        )
    })
}

fn paint_volume(painter: &eframe::egui::Painter, rect: Rect, value: f32) {
    let line = Rect::from_center_size(rect.center(), vec2(4.0, rect.height()));
    painter.rect_filled(line, 2.0, theme::color("border"));
    let center = pos2(rect.center().x, rect.bottom() - 7.0 - (rect.height() - 14.0) * value);
    painter.circle(center, 6.0, theme::color("background"), Stroke::new(2.0, theme::color("border-secondary")));
}

/// Push-to-talk or voice activation, over the arrow beside the microphone.
fn mic_mode_menu(app: &App) -> El {
    let is_auto = app.settings.is("isVoiceActivated");
    let threshold = app.settings.get("voiceThreshold") as f32 / 100.0;
    let loudness = ((app.now * 3.0).sin() * 0.25 + 0.35) as f32;
    let choice = |is_on: bool, value: i64| radio(is_on, move |app: &mut App, _: &Event| app.settings.set("isVoiceActivated", value));
    div("absolute right-0 bottom-full z-1000 flex flex-col gap-[5px] w-[250px] p-[10px] bg-background rounded-[3px] shadow-box-shadow")
        .child(div("").text(t("current-speaking-mode")))
        .child(
            div("flex gap-[5px] items-center h-[26px]")
                .child(choice(!is_auto, 0))
                .child(div("whitespace-nowrap").text(t("default-speaking-mode-key-label")))
                .when(!is_auto, |el| el.child(div("flex flex-1 items-center h-[26px] p-[2px] bg-background border border-border").text(app.settings.text("defaultSpeakingKey")))),
        )
        .child(
            div("flex gap-[5px] items-center h-[26px]")
                .child(choice(is_auto, 1))
                .child(div("whitespace-nowrap").text(t("default-speaking-mode-auto-label")))
                .when(is_auto, |el| {
                    el.child(div("flex-1 h-[20px] cursor-pointer").paint(move |painter, rect| paint_threshold(painter, rect, threshold, loudness)).drag(|app, event| {
                        let place = ((event.pos.x - event.rect.left()) / event.rect.width()).clamp(0.0, 1.0);
                        app.settings.set("voiceThreshold", (place * 100.0).round() as i64);
                    }))
                }),
        )
        .outside(|app, _| app.win().set("mic-mode", 0))
}

/// How loud the microphone is, and the loudness from which on it sends.
pub fn paint_threshold(painter: &eframe::egui::Painter, rect: Rect, threshold: f32, loudness: f32) {
    let bar = Rect::from_center_size(rect.center(), vec2(rect.width(), 8.0));
    let is_active = loudness > threshold;
    let fill = if is_active { theme::rgb(0x0fb300).lerp_to_gamma(theme::rgb(0xbe0000), loudness * loudness) } else { theme::color("text-muted") };
    painter.rect_filled(bar, CornerRadius::same(4), theme::color("text-color-octonary"));
    let filled = Rect::from_min_size(bar.min, vec2(bar.width() * loudness, bar.height()));
    painter.with_clip_rect(filled).rect_filled(bar, CornerRadius::same(4), fill);
    painter.rect_stroke(bar, CornerRadius::same(4), Stroke::new(1.0, theme::color("border")), StrokeKind::Inside);
    let x = bar.left() + (bar.width() - 8.0) * threshold;
    let place = Rect::from_min_size(pos2(x, rect.center().y - 10.0), vec2(8.0, 20.0));
    if let Some(texture) = crate::assets::texture(painter.ctx(), "channel/Thresholdslider.svg", false) {
        let mut mesh = Mesh::with_texture(texture.id);
        mesh.add_rect_with_uv(place, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        painter.add(mesh);
    }
}
