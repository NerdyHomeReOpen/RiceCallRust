//! The left side of the voice-group page: the group, the microphone queue and the channels with their members.

use super::{
    channel, friends, home,
    menu::{self, CardKind, Items, Menu, item, planned, separator, show_card, submenu},
    open_url,
    widgets::{badge_list, level_icon, permission_icon, vip_icon},
};
use crate::{
    app::{App, Window},
    data::{Channel, Id, Member, Visibility, VoiceMode, permission::*},
    dom::{El, div, image},
    i18n::{t, tf},
    popups::Popup,
};

/// Whether the messages stand beside the announcement instead of below it.
pub fn has_three_columns(app: &App) -> bool {
    app.settings.get("channelUIMode") == 1
}

pub fn sidebar_width(app: &App, window: &Window) -> f32 {
    match window.get("server-sidebar") {
        0 if has_three_columns(app) => 250.0,
        0 => friends::SIDEBAR_WIDTH,
        width => width as f32,
    }
}

pub fn view(app: &App, window: &Window) -> El {
    div("flex flex-1 min-h-0")
        .child(
            div("flex flex-col shrink-0 min-h-0 bg-sidebar")
                .w(sidebar_width(app, window))
                .child(server_card(app))
                .child(div("shrink-0 h-[2px] bg-server-card-edge border-t border-t-server-card-border"))
                .child(status_line(app))
                .children(queue(app, window))
                .children(tree(app, window)),
        )
        // The first column of the picture is empty, so the line begins at the second one.
        .child(
            div("resize-handle min-w-[3px] -ml-[3px] cursor-ew-resize bg-[url('/channel/chn_ver_spliter.png')] bg-size-[100%_100%]")
                .drag(|app, event| app.win().set("server-sidebar", event.pos.x.clamp(250.0, 480.0).round() as i64)),
        )
        .child(channel::view(app, window))
}

// ---------------------------------------------------------------------------------------------------------------------
// The group and the queue
// ---------------------------------------------------------------------------------------------------------------------

/// Text on the sidebar has a light edge below its letters.
const RAISED: &str = "text-shadow-[0_1px_0_var(--text-shadow-light)]";

fn server_card(app: &App) -> El {
    let server = app.store.current_server();
    let id = server.id;
    let has_applications = server.permission >= SERVER_ADMIN && !app.store.member_applications.is_empty();
    let buttons = div("flex items-center self-start -mt-[5px] ml-auto")
        .child(
            div("w-[24px] h-[24px] cursor-pointer before:w-[20px] before:h-[16px] before:mx-[2px] before:my-[4px] before:bg-[url('/channel/icon_invite_friend.png')] hover:before:bg-position-[-20px_0] active:before:bg-position-[-40px_0]")
                .click(move |app, _| app.open(Popup::InviteFriend(id))),
        )
        .child(div("w-[2px] h-[20px] mr-[3px] ml-[4px] bg-[url('/channel/icon_v_split.png')] bg-no-repeat"))
        .child(
            div("relative w-[28px] h-[24px] cursor-pointer before:w-[24px] before:h-[16px] before:mx-[2px] before:my-[4px] before:bg-[url('/channel/icon_group_option.png')] hover:before:bg-position-[-24px_0] active:before:bg-position-[-48px_0]")
                .when(has_applications, |el| el.child(div("absolute top-[2px] left-[15px] w-[7px] h-[7px] bg-[url('/ctrl/callout_icon.png')] bg-no-repeat")))
                .click(|app, event| {
                    let items = server_menu(app);
                    app.win().menu = Some(Menu::below(event, items));
                }),
        );
    div("flex shrink-0 gap-[5px] h-[70px] pt-[12px] pr-[5px] pl-[9px] bg-server-card")
        .child(
            div("relative shrink-0 w-[48px] h-[50px] p-px pb-[3px] cursor-pointer before:absolute before:inset-0 before:z-1 before:bg-[url('/channel/server_logo_border.png')] before:bg-no-repeat")
                .child(image(server.avatar.clone(), "w-[46px] h-[46px]"))
                .click(move |app, _| app.open(Popup::ServerSetting(id))),
        )
        .child(
            div("flex flex-1 flex-col min-w-0 h-[45px] mt-[4px]")
                .child(
                    div("flex shrink-0 gap-[3px] items-center min-h-[22px]")
                        .when(server.is_verified, |el| {
                            el.child(div("shrink-0 w-[12px] h-[12px] bg-[url('/icon_verify.png')] bg-no-repeat").title(t("official-verified-server")))
                        })
                        .child(div("line-clamp-2 text-[12px] leading-[14px] text-text-color-quaternary").text(server.name.clone())),
                )
                .child(
                    div("flex flex-1 items-center text-[12px] leading-[14px] text-text-channel-user")
                        .class(RAISED)
                        .child(div("shrink-0 w-[12px] h-[12px] mr-[2px] bg-[url('/channel/ID.png')] bg-no-repeat"))
                        .child(div("mr-[15px]").text(server.display_id.clone()))
                        .child(div("shrink-0 w-[12px] h-[12px] mr-[2px] bg-[url('/channel/member.png')] bg-no-repeat"))
                        .child(div("").text(app.store.online_count().to_string()))
                        .child(buttons),
                ),
        )
}

fn server_menu(app: &App) -> Vec<menu::Item> {
    let server = app.store.current_server();
    let id = server.id;
    let user = app.store.user.id;
    let is_member = server.permission >= MEMBER;
    Items::default()
        .add_if(!is_member, item("apply-member", move |app, _| app.open(Popup::ApplyMember(id))).icon("channel/icon_memberapply.png"))
        .add_if(server.permission >= SERVER_ADMIN, item("member-management", move |app, _| app.open(Popup::ServerSetting(id))).icon("channel/icon_membermgr.png"))
        .add(planned("view-server-admins").icon("channel/channelOption_Mgr.png"))
        .add(separator())
        .add_if(is_member, item("edit-nickname", move |app, _| app.open(Popup::EditNickname(user))).icon("channel/icon_editGroupcard.png"))
        .add_if(is_member, planned("member-group-chat").icon("channel/icon_groupchat.png"))
        .add(item("locate-me", |app, _| app.locate_me()).icon("channel/icon_locateme.png"))
        .add(separator())
        .add(item("report", |_, event| open_url(&event.ctx, "https://ricecall.com/report?type=server")).icon("channel/icon_report.png"))
        .add(
            item(if server.is_favorite { "unfavorite" } else { "favorite" }, move |app, _| home::toggle_favorite(app, id))
                .icon(if server.is_favorite { "channel/icon_uncollect.png" } else { "channel/icon_collect.png" }),
        )
        .build()
}

fn status_line(app: &App) -> El {
    let (latency, round_trip) = (app.store.latency, app.voice.round_trip());
    let column = 4 - (latency.max(round_trip) / 50).min(4);
    div("flex shrink-0 gap-[2px] items-center h-[35px] pt-[3px] pr-[5px] pl-[9px]")
        .child(
            div("shrink-0 w-[20px] h-[20px] cursor-pointer bg-[url('/channel/NetworkStatus.png')] bg-no-repeat")
                .bg_pos(-20.0 * column as f32, 0.0)
                .title(format!("{}\n{}", tf("latency", &[&latency.to_string()]), tf("audio-latency", &[&round_trip.to_string()]))),
        )
        .child(div("truncate text-[15px] text-text-color-quinary").text(channel_name(&app.store.current_channel())))
}

pub fn channel_name(channel: &Channel) -> String {
    if channel.is_lobby { t("lobby") } else { channel.name.clone() }
}

fn label(text: String) -> El {
    div("shrink-0 h-[22px] pl-[10px] text-[12px] leading-[22px] text-text-color-senary").class(RAISED).text(text)
}

const QUEUE_HEIGHT: i64 = 101;

fn queue(app: &App, window: &Window) -> Vec<El> {
    if app.store.current_channel().voice_mode != VoiceMode::Queue {
        return Vec::new();
    }
    let height = window.get("queue-height").max(QUEUE_HEIGHT) as f32;
    let rows = app.store.queue.iter().enumerate().filter_map(|(index, id)| Some(queue_tab(app, app.store.member(*id)?, index as i64 - app.store.queue_direct as i64)));
    vec![
        label(t("mic-order")),
        div("flex shrink-0 flex-col min-w-0 overflow-y-auto").h(height).child(div("flex flex-col").children(rows)),
        div("relative z-1 shrink-0 h-[8px] mr-[10px] -mt-[5px] cursor-ns-resize bg-[url('/channel/chn_tree_split.png')] bg-no-repeat bg-[position:50%_0]").drag(|app, event| {
            // The picture lies over the last 5 px of the list.
            let top = event.rect.top() + 5.0 - app.win().get("queue-height").max(QUEUE_HEIGHT) as f32;
            app.win().set("queue-height", (event.pos.y - top).clamp(QUEUE_HEIGHT as f32, 400.0) as i64);
        }),
    ]
}

/// `place` is 0 for the one whose time runs and -1 for those who speak beside them.
fn queue_tab(app: &App, member: &Member, place: i64) -> El {
    let id = member.user.id;
    let key = format!("queue-{id}");
    div("channel-item")
        .class(RAISED)
        .key(id)
        .class_if(app.selected == key, "selected")
        .child(voice_icon(app, member))
        .child(permission_icon(member.user.gender, member.permission))
        .child(div("text-text-channel-user").text(format!("{}.", place + 1)))
        .when(member.user.vip > 0, |el| el.child(vip_icon(member.user.vip)))
        .child(div("truncate").class(name_color(member)).text(member.display_name()))
        .child(badge_list(&member.user, 5))
        .when(place == 0, |el| {
            let left = app.store.queue_left.unwrap_or(180 - app.now as i64 % 180);
            el.child(div("mic-time flex items-center px-[4px] ml-auto text-text-color-quaternary").text(format!("{left}s")))
        })
        .click(move |app, _| app.select(&key))
        .double_click(move |app, _| app.message_to(id))
        .hover(show_card(CardKind::Member(id)))
        .menu(move |app, event| {
            let items = queue_menu(app, id, place);
            app.win().menu = Some(Menu::at_pointer(event, items));
        })
}

// ---------------------------------------------------------------------------------------------------------------------
// Channels
// ---------------------------------------------------------------------------------------------------------------------

fn tree(app: &App, window: &Window) -> Vec<El> {
    let is_current = window.is("tree-current");
    let current = app.store.current_channel();
    let rows: Vec<El> = if is_current {
        vec![channel_tab(app, &current, false)]
    } else {
        app.store.channels.iter().filter(|channel| channel.category.is_none()).map(|channel| channel_tab(app, channel, false)).collect()
    };
    let title = if is_current { format!("{} ({})", t("users"), app.store.members_in(current.id).len()) } else { t("all-channel") };
    let tab = |is_selected: bool, picture: &'static str, label: &str, value: i64| {
        div("channel-tab before:w-[18px] before:h-[18px] before:mr-[-1px] before:ml-[-3px]")
            .class(picture)
            .class(if is_selected { "selected before:bg-position-[0_-18px] hover:before:bg-position-[-18px_-18px]" } else { "before:bg-position-[0_0] hover:before:bg-position-[-18px_0]" })
            .text(t(label))
            .click(move |app, _| app.win().set("tree-current", value))
    };
    vec![
        label(title),
        div("flex flex-1 flex-col min-w-0 min-h-0 overflow-y-auto").key("tree").child(div("flex shrink-0 flex-col").children(rows)).menu(|app, event| {
            let items = tree_menu(app);
            app.win().menu = Some(Menu::at_pointer(event, items));
        }),
        // Long names take the space between the tabs and around the icons first.
        div("flex shrink-0 h-[34px] mt-[3px] frame-[channel/tab_chn_bg.png,2_0_0_fill]")
            .child(div("flex flex-1 justify-end").child(tab(is_current, "before:bg-[url('/channel/rdb_cur_channel.png')]", "current-channel", 1)))
            .child(div("w-[15px]"))
            .child(
                div("flex flex-1")
                    .child(tab(!is_current, "before:bg-[url('/channel/rdb_all_channel.png')]", "all-channel", 0))
                    // The style of the list and the search do not exist yet.
                    .child(div("disabled flex flex-[1_0_17px] items-center justify-center max-w-[22px] h-[22px] mt-[7px] before:w-[12px] before:h-[14px] before:bg-[url('/channel/icon_mode_channel_firstlevel.png')] before:opacity-50"))
                    .child(div("disabled flex flex-[1_0_16px] items-center justify-center max-w-[22px] h-[22px] mt-[6px] mr-[6px] ml-auto before:w-[16px] before:h-[16px] before:bg-[url('/icon_search.png')] before:bg-position-[-48px_0]")),
            ),
    ]
}

/// A channel or category with its members and, for a category, its channels.
fn channel_tab(app: &App, channel: &Channel, is_inside: bool) -> El {
    let id = channel.id;
    let key = format!("channel-{id}");
    let is_expanded = !app.collapsed.contains(&key);
    let members = app.store.members_in(id);
    let has_user = app.store.channel == id;
    let is_readonly = channel.visibility == Visibility::Readonly;
    // Column and row of the plus and the minus in `channelIcon.png`.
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

    let row = div("channel-item")
        .class_if(is_inside, "pl-[25px]")
        .class_if(app.selected == key, "selected")
        .child(
            div("min-w-[14px] min-h-[14px] cursor-pointer bg-[url('/channel/channelIcon.png')] bg-no-repeat")
                .bg_pos(-14.0 * column as f32, -14.0 * row as f32)
                .click(move |app, _| app.toggle_collapsed(&fold_key)),
        )
        .child(div("truncate").class(if channel.is_reception { "text-text-warning" } else { "text-text-color-secondary" }).text(channel_name(channel)))
        .when(!is_readonly, |el| el.child(div("shrink-0 ml-[2px] text-text-muted").text(format!("({}{limit})", members.len()))))
        .when(!is_expanded && has_user, |el| el.child(div(MY_PLACE)))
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
    div("flex shrink-0 flex-col").key(id).child(row).when(is_expanded, |el| {
        el.children(members.into_iter().map(|member| member_tab(app, member, is_inside)))
            .children(app.store.channels.iter().filter(|inner| inner.category == Some(id)).map(|inner| channel_tab(app, inner, true)))
    })
}

/// The mark at the right end of the row where the user is.
const MY_PLACE: &str = "absolute right-[2px] w-[16px] h-[16px] cursor-pointer bg-[url('/mylocation.png')] bg-no-repeat";

/// Enters a channel; private ones ask for their password first.
pub fn join_channel(app: &mut App, id: Id) {
    let level = app.store.current_server().permission;
    match app.store.channel_by_id(id).map(|channel| channel.visibility) {
        Some(Visibility::Private) if level < CHANNEL_MOD => app.open(Popup::ChannelPassword(id)),
        Some(Visibility::Member) if level < MEMBER => {}
        _ => app.store.enter_channel(id, None),
    }
}

fn drop_members(app: &mut App, channel: Id) {
    for id in std::mem::take(&mut app.dragged) {
        if Rights::over(app, id).can_move {
            app.store.move_member(id, channel);
        }
    }
}

fn voice_icon(app: &App, member: &Member) -> El {
    let column = if member.is_voice_muted {
        1
    } else if member.is_speaking || app.is_talking(member.user.id) {
        2
    } else {
        3
    };
    div("min-w-[12px] h-[12px] bg-[url('/channel/audioState.png')] bg-no-repeat").bg_pos(-12.0 * column as f32, 0.0)
}

fn name_color(member: &Member) -> &'static str {
    if member.user.vip > 0 {
        "text-text-vip-name"
    } else if member.nickname.is_some() {
        "text-text-nickname"
    } else {
        "text-text-channel-user"
    }
}

fn member_tab(app: &App, member: &Member, is_inside: bool) -> El {
    let id = member.user.id;
    let key = format!("user-{id}");
    let is_self = id == app.store.user.id;
    div("channel-item h-[24px]")
        .class(RAISED)
        .key(("member", id))
        .class_if(is_inside, "pl-[25px]")
        .class_if(app.selected == key, "selected")
        .child(
            div("flex shrink-0 -mr-[2px]")
                .child(div("w-[12px] h-[12px] bg-[url('/channel/audioState.png')] bg-no-repeat").bg_pos(if member.is_text_muted { 0.0 } else { -36.0 }, 0.0))
                .child(voice_icon(app, member)),
        )
        .child(permission_icon(member.user.gender, member.permission))
        .when(member.user.vip > 0, |el| el.child(vip_icon(member.user.vip)))
        .child(div("mr-[6px] truncate").class(name_color(member)).text(member.display_name()))
        .child(level_icon(&member.user, false))
        .child(badge_list(&member.user, 5))
        .when(is_self, |el| el.child(div(MY_PLACE)))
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

/// The submenu with which a member becomes a moderator or administrator, or stops being a member; only administrators where no channel is meant.
pub fn member_management(app: &App, id: Id, is_in_channel: bool) -> menu::Item {
    let own = app.store.current_server().permission;
    let member = app.store.member(id);
    let level = member.map_or(GUEST, |member| member.permission);
    let is_in_category = member.and_then(|m| m.channel).and_then(|id| app.store.channel_by_id(id)).is_some_and(|channel| channel.category.is_some());
    let change = |set: &'static str, unset: &'static str, wanted: u8| {
        let is_set = level >= wanted;
        item(if is_set { unset } else { set }, move |app, _| app.store.set_permission(id, wanted, !is_set))
    };
    let items = Items::default()
        .add_if(own >= SERVER_ADMIN && (MEMBER..SERVER_OWNER).contains(&level), item("terminate-member", move |app, _| app.open(Popup::terminate_member(app, id))))
        .add_if(is_in_channel && is_in_category && own >= CHANNEL_ADMIN && level < CHANNEL_ADMIN, change("set-channel-mod", "unset-channel-mod", CHANNEL_MOD))
        .add_if(is_in_channel && own >= SERVER_ADMIN && level < SERVER_ADMIN, change("set-channel-admin", "unset-channel-admin", CHANNEL_ADMIN))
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
        .add_if(!rights.is_self && is_queue && rights.is_moderator, item("add-to-queue", move |app, _| app.store.add_to_queue(id)).disabled(app.store.queue.contains(&id)));
    person_items(app, id, items, rights.can_move && !rights.is_in_same_channel)
}

fn queue_menu(app: &App, id: Id, place: i64) -> Vec<menu::Item> {
    let is_moderator = Rights::over(app, id).is_moderator;
    let last = (app.store.queue.len() - app.store.queue_direct) as i64 - 1;
    let items = Items::default()
        .add_if(place == 0 && is_moderator, item("increase-queue-time", move |app, _| app.store.add_queue_time(id)))
        .add_if(place > 1 && is_moderator, item("move-up-queue", move |app, _| app.store.move_in_queue(id, place as usize, place as usize - 1)))
        .add_if(place > 0 && place < last && is_moderator, item("move-down-queue", move |app, _| app.store.move_in_queue(id, place as usize, place as usize + 1)))
        .add_if(place > 1 && is_moderator, item("move-to-queue-position-2", move |app, _| app.store.move_in_queue(id, place as usize, 1)))
        .add_if(is_moderator, item("remove-from-queue", move |app, _| app.store.remove_from_queue(id)))
        .add_if(is_moderator, item("clear-queue", |app, _| app.store.clear_queue()))
        .add(separator())
        .add_if(is_moderator, planned("share-mic-with-user"))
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
        .add_if(rights.can_mute, item(if is_voice_muted { "unforbid-voice" } else { "forbid-voice" }, move |app, _| app.store.mute(id, false, !is_voice_muted)))
        .add_if(rights.can_mute, item(if is_text_muted { "unforbid-text" } else { "forbid-text" }, move |app, _| app.store.mute(id, true, !is_text_muted)))
        .add_if(rights.can_kick_from_channel, item("kick-channel", move |app, _| app.open(Popup::KickFromChannel(id))))
        .add_if(rights.can_kick_from_server, item("kick-server", move |app, _| app.open(Popup::KickFromServer(id))))
        .add_if(rights.can_kick_from_server, item("block", move |app, _| app.open(Popup::BlockMember(id))))
        .add(separator())
        .add_if(rights.is_self && (MEMBER..SERVER_OWNER).contains(&own), item("terminate-self-membership", move |app, _| app.open(Popup::terminate_self(server))))
        .add_if(rights.can_invite, item("invite-to-be-member", move |app, _| app.open(Popup::InviteMember(id))))
        .add_if(rights.can_manage, member_management(app, id, true))
        .build()
}

fn channel_menu(app: &App, id: Id) -> Vec<menu::Item> {
    let Some(channel) = app.store.channel_by_id(id) else { return Vec::new() };
    let own = app.store.current_server().permission;
    let is_current = app.store.channel == id;
    let parent = channel.category.unwrap_or(id);
    let others: Vec<Id> = app.store.members_in(id).into_iter().map(|member| member.user.id).filter(|member| *member != app.store.user.id).collect();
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
        .add_if(
            !is_current && own >= CHANNEL_MOD && !others.is_empty(),
            item("move-all-user-to-channel", move |app, _| {
                for id in &others {
                    app.store.move_member(*id, app.store.channel);
                }
            }),
        )
        .add_if(own >= SERVER_ADMIN, item("channel-order", |app, _| app.open(Popup::EditChannelOrder)))
        .add(separator())
        .add_if(
            !channel.is_reception && own >= SERVER_ADMIN,
            item("set-reception-lobby", move |app, _| app.store.set_reception(id)).disabled(is_closed || channel.visibility == Visibility::Private),
        )
        .add_if(own >= SERVER_ADMIN, planned("set-navigation-channel"))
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
        .add_if(is_admin, item("channel-order", |app, _| app.open(Popup::EditChannelOrder)))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let ctx = eframe::egui::Context::default();
        let mut app = App::new(&ctx);
        app.store = crate::data::sample_store();
        app.set_locale(&ctx, "zh-TW");
        app
    }

    fn shown(items: Vec<menu::Item>) -> String {
        items.iter().map(menu::Item::shown).collect::<Vec<_>>().join(" ")
    }

    // The texts are those in the pictures of the App.
    #[test]
    fn the_menu_of_the_group_has_the_items_of_the_app() {
        let mut app = app();
        assert_eq!(shown(server_menu(&app)), "會員管理 查看管理員* - 修改群名片 會員群聊* 定位我自己 - 舉報 加入收藏");
        app.store.servers.iter_mut().filter(|server| server.id == 3).for_each(|server| server.permission = GUEST);
        assert_eq!(shown(server_menu(&app)), "申請會員 查看管理員* - 定位我自己 - 舉報 加入收藏");
    }

    #[test]
    fn the_menu_of_a_member_has_the_items_of_the_app() {
        let app = app();
        let expected = "將此人添加到麥序 傳送即時訊息 檢視個人檔案 新增好友 拒聽此人語音 修改群名片 - 禁止此人語音 禁止文字 踢出頻道 踢出群 封鎖 - 會員管理";
        assert_eq!(shown(member_menu(&app, 201)), expected);
    }

    #[test]
    fn planned_items_of_channels_and_the_queue_are_gray() {
        let mut app = app();
        assert!(shown(channel_menu(&app, 3)).ends_with(&format!("{}*", t("set-navigation-channel"))));
        app.store.queue = vec![201, 202, 203];
        let items = shown(queue_menu(&app, 203, 2));
        assert!(items.contains(&format!("{} {} {} - {}*", t("move-to-queue-position-2"), t("remove-from-queue"), t("clear-queue"), t("share-mic-with-user"))), "{items}");
    }
}
