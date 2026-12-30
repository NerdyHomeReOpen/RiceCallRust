//! The left side of the voice-group page: the group, the microphone queue and the channels with their members.

use eframe::egui::{Pos2, Vec2};

use super::{
    channel, friends, home,
    menu::{self, CardKind, Items, Menu, item, planned, separator, show_card, submenu},
    open_url,
    widgets::{badge_list, level_icon, permission_icon, vip_icon},
};
use crate::{
    app::{App, Window},
    data::{Channel, Id, Member, Visibility, VoiceMode, permission::*},
    dom::{Anchor, El, Event, div, image},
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
    let has_applications = app.store.level() >= SERVER_ADMIN && !app.store.member_applications.is_empty();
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
    let level = app.store.level();
    let is_member = level >= MEMBER;
    let report = format!("https://ricecall.com/report?type=server&id={}", app.store.name_of(id));
    Items::default()
        .add_if(!is_member, item("apply-member", move |app, _| app.open(Popup::apply_member(app, id))).icon("channel/icon_memberapply.png"))
        .add_if(level >= SERVER_ADMIN, item("member-management", move |app, _| app.open(Popup::ServerSetting(id))).icon("channel/icon_membermgr.png"))
        .add(planned("view-server-admins").icon("channel/channelOption_Mgr.png"))
        .add(separator())
        .add_if(is_member, item("edit-nickname", move |app, _| app.open(Popup::EditNickname(user))).icon("channel/icon_editGroupcard.png"))
        .add_if(is_member, planned("member-group-chat").icon("channel/icon_groupchat.png"))
        .add(item("locate-me", |app, _| app.locate_me()).icon("channel/icon_locateme.png"))
        .add(separator())
        .add(item("report", move |_, event| open_url(&event.ctx, &report)).icon("channel/icon_report.png"))
        .add(
            item(if server.is_favorite { "unfavorite" } else { "favorite" }, move |app, _| home::toggle_favorite(app, id))
                .icon(if server.is_favorite { "channel/icon_uncollect.png" } else { "channel/icon_collect.png" }),
        )
        .build()
}

fn status_line(app: &App) -> El {
    let (latency, round_trip) = (app.store.latency, app.voice.round_trip());
    let column = 4 - (latency.max(round_trip) / 50).min(4);
    // Nothing is known at first.
    let shown = |time: u32| if time == 0 { "-".to_owned() } else { time.to_string() };
    div("flex shrink-0 gap-[2px] items-center h-[35px] pt-[3px] pr-[5px] pl-[9px]")
        .child(
            div("shrink-0 w-[20px] h-[20px] cursor-pointer bg-[url('/channel/NetworkStatus.png')] bg-no-repeat")
                .bg_pos(-20.0 * column as f32, 0.0)
                .title(format!("{}\n{}", tf("latency", &[&shown(latency)]), tf("audio-latency", &[&shown(round_trip)]))),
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
    let height = window.get("queue-height").max(QUEUE_HEIGHT);
    // Those who speak beside the others are not shown.
    let waiting = app.store.queue.iter().skip(app.store.queue_direct).enumerate();
    let rows = waiting.filter_map(|(place, id)| Some(queue_tab(app, app.store.member(*id)?, place as i64)));
    vec![
        label(t("mic-order")),
        // It never takes more room than the channels.
        div("flex flex-1 flex-col min-w-0 min-h-[101px] overflow-y-auto").key("queue").max_h(height as f32).child(div("flex shrink-0 flex-col").children(rows)),
        div("relative z-1 shrink-0 h-[8px] mr-[10px] -mt-[5px] cursor-ns-resize bg-[url('/channel/chn_tree_split.png')] bg-no-repeat bg-[position:50%_0]")
            .drag(|app, event| app.win().set("queue-height", (event.pos.y - event.before.top()) as i64)),
    ]
}

/// `place` is 0 for the one whose time runs.
fn queue_tab(app: &App, member: &Member, place: i64) -> El {
    let id = member.user.id;
    let key = format!("queue-{id}");
    div("channel-item")
        .class(RAISED)
        .key(id)
        .class_if(app.selected == key, "selected")
        .child(voice_icon(app, member, place == 0 && app.store.is_held_back()))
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
        vec![channel_tab(app, &current, Depth::Alone)]
    } else {
        app.store.channels.iter().filter(|channel| channel.category.is_none()).map(|channel| channel_tab(app, channel, Depth::Top)).collect()
    };
    let title = if is_current { format!("{} ({})", t("users"), app.store.members_in(current.id).len()) } else { t("all-channel") };
    let tab = |is_selected: bool, picture: &'static str, label: &str, value: i64| {
        div("channel-tab before:w-[18px] before:h-[18px] before:mr-[-1px] before:ml-[-3px]")
            .class(picture)
            .class(if is_selected { "selected before:bg-position-[0_-18px] hover:before:bg-position-[-18px_-18px]" } else { "before:bg-position-[0_0] hover:before:bg-position-[-18px_0]" })
            .text(t(label))
            .click(move |app, _| {
                if app.win().get("tree-current") != value {
                    app.win().set("tree-current", value);
                    // The list is a new one, with everything open, and it begins at the user.
                    app.open_channels();
                    if value == 0 {
                        app.show_me();
                    }
                }
            })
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

#[derive(Clone, Copy, PartialEq)]
enum Depth {
    /// The channel where the user is, without anything else.
    Alone,
    Top,
    InCategory,
}

/// A channel or category with its members and, for a category, its channels.
fn channel_tab(app: &App, channel: &Channel, depth: Depth) -> El {
    let id = channel.id;
    let is_inside = depth == Depth::InCategory;
    let key = format!("channel-{id}");
    let is_expanded = !app.collapsed.contains(&key);
    let members = app.store.members_in(id);
    let has_user = app.store.channel == id;
    let select_key = key.clone();
    let level = app.store.level_in(id);
    let users = if level >= CHANNEL_MOD { app.store.movable(&members, level) } else { Vec::new() };

    let row = channel_row(app, channel)
        .class_if(is_inside, "pl-[25px]")
        .class_if(app.selected == key, "selected")
        .when(!is_expanded && has_user, |el| el.child(div(MY_PLACE)))
        .click(move |app, _| app.select(&select_key))
        .double_click(move |app, _| join_channel(app, id))
        .drag(move |app, event| drag_members(app, event, users, id, true))
        .drop(move |app, _| drop_members(app, id))
        .menu(move |app, event| {
            let items = channel_menu(app, id);
            app.win().menu = Some(Menu::at_pointer(event, items));
        });
    div("flex shrink-0 flex-col").key(id).child(row).when(is_expanded, |el| {
        el.children(members.into_iter().map(|member| member_tab(app, member, is_inside)))
            .children(app.store.channels.iter().filter(|inner| depth == Depth::Top && inner.category == Some(id)).map(|inner| channel_tab(app, inner, Depth::InCategory)))
    })
}

/// What a row shows of a channel: the sign that opens and closes it, its name and how many people are in it.
fn channel_row(app: &App, channel: &Channel) -> El {
    let key = format!("channel-{}", channel.id);
    let is_expanded = !app.collapsed.contains(&key);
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
    let count = app.store.members_in(channel.id).len();
    div("channel-item")
        .child(
            div("min-w-[14px] min-h-[14px] cursor-pointer bg-[url('/channel/channelIcon.png')] bg-no-repeat")
                .bg_pos(-14.0 * column as f32, -14.0 * row as f32)
                .click(move |app, _| {
                    app.toggle_collapsed(&key);
                    app.select(&key);
                }),
        )
        .child(div("truncate").class(if channel.is_reception { "text-text-warning" } else { "text-text-color-secondary" }).text(channel_name(channel)))
        .when(channel.visibility != Visibility::Readonly, |el| el.child(div("shrink-0 ml-[2px] text-text-muted").text(format!("({count}{limit})"))))
}

/// The mark at the right end of the row where the user is.
const MY_PLACE: &str = "absolute right-[2px] w-[16px] h-[16px] cursor-pointer bg-[url('/mylocation.png')] bg-no-repeat";

/// Enters a channel; private ones ask for their password first. The service says why it refuses the others.
pub fn join_channel(app: &mut App, id: Id) {
    let is_private = app.store.channel_by_id(id).is_some_and(|channel| channel.visibility == Visibility::Private);
    if is_private && app.store.level_in(id) < CHANNEL_MOD {
        app.open(Popup::ChannelPassword(id));
    } else {
        app.store.enter_channel(id, None);
    }
}

/// People who are being dragged out of a channel.
pub struct Dragged {
    users: Vec<Id>,
    from: Id,
    /// The row that follows the pointer: that of the channel or of its one member.
    is_channel: bool,
    width: f32,
    /// Its corner, and the pointer as seen from there.
    place: Pos2,
    grab: Vec2,
}

impl Dragged {
    pub fn view(&self, app: &App) -> Option<El> {
        let row = if self.is_channel { channel_row(app, app.store.channel_by_id(self.from)?) } else { member_row(app, app.store.member(*self.users.first()?)?) };
        Some(row.class("fixed! z-10000 opacity-70 pointer-events-none").w(self.width).anchor(Anchor::At { pos: self.place, is_right: true, is_down: true }))
    }
}

fn drag_members(app: &mut App, event: &Event, users: Vec<Id>, from: Id, is_channel: bool) {
    if let Some(dragged) = &mut app.dragged {
        dragged.place = event.pos - dragged.grab;
    } else if !users.is_empty() {
        let start = event.ctx.input(|i| i.pointer.press_origin()).unwrap_or(event.pos);
        // Whoever only presses the button does not drag yet.
        if start.distance(event.pos) > DRAG_BEGINS {
            let grab = start - event.rect.min;
            app.dragged = Some(Dragged { users, from, is_channel, width: event.rect.width(), place: event.pos - grab, grab });
        }
    }
}

const DRAG_BEGINS: f32 = 4.0;

fn drop_members(app: &mut App, to: Id) {
    let Some(Dragged { users, from, .. }) = app.dragged.take() else { return };
    let is_closed = app.store.channel_by_id(to).is_none_or(|channel| channel.visibility == Visibility::Readonly);
    if from != to && !is_closed && app.store.level_in(to) >= CHANNEL_MOD {
        app.open(Popup::move_members(users, to));
    }
}

/// Whether the member speaks. `is_held_back` is for one who has the microphone but may not use it now.
fn voice_icon(app: &App, member: &Member, is_held_back: bool) -> El {
    let column = if member.is_voice_muted || is_held_back || app.muted.contains(&member.user.id) {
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
    let place = member.channel.unwrap_or(0);
    let level = app.store.level_in(place);
    let users = if !is_self && level >= CHANNEL_MOD && member.permission < level { vec![id] } else { Vec::new() };
    member_row(app, member)
        .key(("member", id))
        .class_if(is_inside, "pl-[25px]")
        .class_if(app.selected == key, "selected")
        .when(is_self, |el| el.child(div(MY_PLACE)).mark("me"))
        .click(move |app, _| app.select(&key))
        .double_click(move |app, _| app.message_to(id))
        .hover(show_card(CardKind::Member(id)))
        .drag(move |app, event| drag_members(app, event, users, place, false))
        .drop(|app, _| app.dragged = None)
        .menu(move |app, event| {
            let items = member_menu(app, id);
            app.win().menu = Some(Menu::at_pointer(event, items));
        })
}

/// What a row shows of a member.
fn member_row(app: &App, member: &Member) -> El {
    div("channel-item h-[24px]")
        .class(RAISED)
        .child(
            div("flex shrink-0 -mr-[2px]")
                .child(div("w-[12px] h-[12px] bg-[url('/channel/audioState.png')] bg-no-repeat").bg_pos(if member.is_text_muted { 0.0 } else { -36.0 }, 0.0))
                .child(voice_icon(app, member, false)),
        )
        .child(permission_icon(member.user.gender, member.permission))
        .when(member.user.vip > 0, |el| el.child(vip_icon(member.user.vip)))
        .child(div("mr-[6px] truncate").class(name_color(member)).text(member.display_name()))
        .child(level_icon(&member.user, false))
        .child(badge_list(&member.user, 5))
}

/// What the user may do to another member; `hooks/context-menus` of the App decides the same way.
pub struct Rights {
    pub is_self: bool,
    /// The user's level in the channel this is about.
    pub own: u8,
    pub is_moderator: bool,
    pub can_mute: bool,
    pub can_kick_from_channel: bool,
    pub can_kick_from_server: bool,
    pub can_edit_nickname: bool,
    pub can_invite: bool,
    pub can_manage: bool,
}

impl Rights {
    pub fn over(app: &App, id: Id, channel: Id) -> Self {
        let own = app.store.level_in(channel);
        let member = app.store.member(id);
        let level = member.map_or(GUEST, |member| member.permission);
        let is_self = id == app.store.user.id;
        let is_lower = level < own;
        let is_in_lobby = member.and_then(|member| member.channel).and_then(|id| app.store.channel_by_id(id)).is_some_and(|channel| channel.is_lobby);
        let is_moderator = own >= CHANNEL_MOD;
        Self {
            is_self,
            own,
            is_moderator,
            can_mute: !is_self && is_lower && is_moderator,
            can_kick_from_channel: !is_self && is_lower && !is_in_lobby && is_moderator,
            can_kick_from_server: !is_self && is_lower && own >= SERVER_ADMIN,
            can_edit_nickname: (is_self || (own >= SERVER_ADMIN && is_lower)) && level >= MEMBER,
            can_invite: !is_self && level < MEMBER && own >= SERVER_ADMIN,
            can_manage: !is_self && is_lower && level >= MEMBER && is_moderator,
        }
    }
}

/// The submenu with which a member becomes a moderator or administrator, or stops being a member; only administrators where no channel is meant.
/// `level` is what the member may do. Nothing when the user may do none of this.
pub fn member_management(app: &App, id: Id, level: u8, channel: Option<Id>) -> Option<menu::Item> {
    let own = channel.map_or_else(|| app.store.server_by_id(app.here()).map_or(0, |server| app.store.level_of(server)), |channel| app.store.level_in(channel));
    let category = channel.and_then(|id| app.store.channel_by_id(id)).and_then(|channel| channel.category);
    let place = channel.unwrap_or(0);
    let server = app.here();
    let change = |set: &'static str, unset: &'static str, wanted: u8, place: Id| {
        let is_set = level >= wanted;
        item(if is_set { unset } else { set }, move |app, _| app.store.set_permission(server, id, wanted, !is_set, place))
    };
    let can_terminate = id != app.store.user.id && own >= SERVER_ADMIN && level < own && (MEMBER..SERVER_OWNER).contains(&level);
    let items = Items::default()
        .add_if(can_terminate, item("terminate-member", move |app, _| app.open(Popup::terminate_member(app, id))))
        .add_if(category.is_some() && own >= CHANNEL_ADMIN && level < CHANNEL_ADMIN, change("set-channel-mod", "unset-channel-mod", CHANNEL_MOD, place))
        .add_if(channel.is_some() && own >= SERVER_ADMIN && level < SERVER_ADMIN, change("set-channel-admin", "unset-channel-admin", CHANNEL_ADMIN, category.unwrap_or(place)))
        .add_if(own >= SERVER_OWNER && level < SERVER_OWNER, change("set-server-admin", "unset-server-admin", SERVER_ADMIN, 0))
        .build();
    (!items.is_empty()).then(|| submenu("member-management", items))
}

fn member_menu(app: &App, id: Id) -> Vec<menu::Item> {
    let channel = app.store.member(id).and_then(|member| member.channel).unwrap_or(0);
    let is_queue = app.store.channel_by_id(channel).is_some_and(|channel| channel.voice_mode == VoiceMode::Queue);
    let rights = Rights::over(app, id, channel);
    let level = app.store.member(id).map_or(GUEST, |member| member.permission);
    let is_elsewhere = !rights.is_self && channel != app.store.channel;
    let can_move = is_elsewhere && level <= rights.own && rights.is_moderator && app.store.level_in(app.store.channel) >= CHANNEL_MOD;
    let items = Items::default()
        .add_if(is_elsewhere, item("join-user-channel", move |app, _| join_channel(app, channel)))
        .add_if(!rights.is_self && is_queue && rights.is_moderator, item("add-to-queue", move |app, _| app.store.add_to_queue(id, channel)).disabled(app.store.queue.contains(&id)));
    person_items(app, id, channel, items, can_move)
}

fn queue_menu(app: &App, id: Id, place: i64) -> Vec<menu::Item> {
    let is_moderator = Rights::over(app, id, app.store.channel).is_moderator;
    let last = (app.store.queue.len() - app.store.queue_direct) as i64 - 1;
    let items = Items::default()
        .add_if(place == 0 && is_moderator, item("increase-queue-time", move |app, _| app.store.add_queue_time(id)))
        .add_if(place > 1 && is_moderator, item("move-up-queue", move |app, _| app.store.move_in_queue(id, place as usize, place as usize - 1)))
        .add_if(place > 0 && place < last && is_moderator, item("move-down-queue", move |app, _| app.store.move_in_queue(id, place as usize, place as usize + 1)))
        .add_if(place > 1 && is_moderator, item("move-to-queue-position-2", move |app, _| app.store.move_in_queue(id, place as usize, 1)))
        .add_if(is_moderator, item("remove-from-queue", move |app, _| app.open(Popup::remove_from_queue(app, id))))
        .add_if(is_moderator, item("clear-queue", |app, _| app.open(Popup::clear_queue())))
        .add(separator())
        .add_if(is_moderator, planned("share-mic-with-user"))
        .add(separator());
    person_items(app, id, app.store.channel, items, false)
}

/// The items about a person that the member and the queue menu share.
fn person_items(app: &App, id: Id, channel: Id, items: Items, can_move: bool) -> Vec<menu::Item> {
    let rights = Rights::over(app, id, channel);
    let member = app.store.member(id);
    let level = member.map_or(GUEST, |member| member.permission);
    let (is_voice_muted, is_text_muted) = member.map_or((false, false), |member| (member.is_voice_muted, member.is_text_muted));
    let is_muted = app.muted.contains(&id);
    let server = app.store.current_server().id;
    let management = member_management(app, id, level, Some(channel)).filter(|_| rights.can_manage);
    items
        .add_if(!rights.is_self, item("direct-message", move |app, _| app.open(Popup::DirectMessage(id))))
        .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
        .add_if(!rights.is_self && !app.store.is_friend(id), item("add-friend", move |app, _| app.open(Popup::ApplyFriend(id))))
        .add_if(
            !rights.is_self,
            item(if is_muted { "unmute" } else { "mute" }, move |app, _| app.toggle_user(id)),
        )
        .add_if(rights.can_edit_nickname, item("edit-nickname", move |app, _| app.open(Popup::EditNickname(id))))
        .add(separator())
        .add_if(can_move, item("move-to-channel", move |app, _| app.open(Popup::move_members(vec![id], app.store.channel))))
        .add(separator())
        .add_if(rights.can_mute, item(if is_voice_muted { "unforbid-voice" } else { "forbid-voice" }, move |app, _| app.store.mute(id, false, !is_voice_muted)))
        .add_if(rights.can_mute, item(if is_text_muted { "unforbid-text" } else { "forbid-text" }, move |app, _| app.store.mute(id, true, !is_text_muted)))
        .add_if(rights.can_kick_from_channel, item("kick-channel", move |app, _| app.open(Popup::KickFromChannel(id))))
        .add_if(rights.can_kick_from_server, item("kick-server", move |app, _| app.open(Popup::KickFromServer(id))))
        .add_if(rights.can_kick_from_server, item("block", move |app, _| app.open(Popup::BlockMember(id))))
        .add(separator())
        .add_if(rights.is_self && (MEMBER..SERVER_OWNER).contains(&rights.own), item("terminate-self-membership", move |app, _| app.open(Popup::terminate_self(server))))
        .add_if(rights.can_invite, item("invite-to-be-member", move |app, _| app.open(Popup::InviteMember(id))))
        .add_some(management)
        .build()
}

fn channel_menu(app: &App, id: Id) -> Vec<menu::Item> {
    let Some(channel) = app.store.channel_by_id(id) else { return Vec::new() };
    let own = app.store.level_in(id);
    let is_current = app.store.channel == id;
    let parent = channel.category.unwrap_or(id);
    let inside = app.store.members_in(id);
    let here = app.store.movable(&inside, own);
    let everybody = app.store.movable(&app.store.members.iter().collect::<Vec<_>>(), own);
    let needed = if channel.category.is_some() { CHANNEL_ADMIN } else { SERVER_ADMIN };
    let is_closed = channel.visibility == Visibility::Readonly;
    let is_full = channel.user_limit > 0 && channel.user_limit as usize <= inside.len();
    let can_join = !is_closed && (channel.visibility != Visibility::Member || own >= MEMBER) && (!is_full || own >= CHANNEL_MOD);
    let can_move = !is_current && app.store.level_in(app.store.channel) >= CHANNEL_MOD && own >= CHANNEL_MOD && !here.is_empty();
    let to_move = here.clone();
    Items::default()
        .add_if(!is_current, item("join-channel", move |app, _| join_channel(app, id)).disabled(!can_join))
        .add(item("view-or-edit", move |app, _| app.open(Popup::ChannelSetting(id))))
        .add(separator())
        .add_if(own >= SERVER_ADMIN, item("create-channel", |app, _| app.open(Popup::CreateChannel(None))))
        .add_if(!channel.is_lobby && own >= CHANNEL_ADMIN, item("create-sub-channel", move |app, _| app.open(Popup::CreateChannel(Some(parent)))))
        .add_if(!channel.is_lobby && own >= needed, item("delete-channel", move |app, _| app.open(Popup::delete_channel(app, id))))
        .add(separator())
        .add_if(own >= CHANNEL_MOD, item("broadcast", move |app, _| app.open(Popup::ServerBroadcast(id))))
        .add_if(can_move, item("move-all-user-to-channel", move |app, _| app.open(Popup::move_members(to_move.clone(), app.store.channel))))
        .add_if(own >= SERVER_ADMIN, item("channel-order", |app, _| app.open(Popup::EditChannelOrder)))
        .add(separator())
        .add_if(own >= STAFF && !here.is_empty(), item("kick-channel-users-from-server", move |app, _| app.open(Popup::kick_members(here.clone()))))
        .add_if(own >= STAFF && !everybody.is_empty(), item("kick-all-users-from-server", move |app, _| app.open(Popup::kick_members(everybody.clone()))))
        .add(separator())
        .add_if(
            !channel.is_reception && own >= SERVER_ADMIN,
            item("set-reception-lobby", move |app, _| app.store.set_reception(id)).disabled(is_closed || channel.visibility == Visibility::Private),
        )
        .add_if(own >= SERVER_ADMIN, planned("set-navigation-channel"))
        .build()
}

fn tree_menu(app: &App) -> Vec<menu::Item> {
    let own = app.store.level();
    let is_admin = own >= SERVER_ADMIN;
    let channel = app.store.channel;
    let everybody = app.store.movable(&app.store.members.iter().collect::<Vec<_>>(), own);
    Items::default()
        .add_if(is_admin, item("create-channel", |app, _| app.open(Popup::CreateChannel(None))))
        .add(separator())
        .add_if(own >= STAFF && !everybody.is_empty(), item("kick-all-users-from-server", move |app, _| app.open(Popup::kick_members(everybody.clone()))))
        .add(separator())
        .add_if(is_admin, item("broadcast", move |app, _| app.open(Popup::ServerBroadcast(channel))))
        .add(separator())
        .add_if(is_admin, item("channel-order", |app, _| app.open(Popup::EditChannelOrder)))
        .build()
}

#[cfg(test)]
mod tests {
    use eframe::egui::Rect;

    use super::*;

    fn dragged(users: Vec<Id>) -> Dragged {
        Dragged { users, from: 2, is_channel: false, width: 0.0, place: Pos2::ZERO, grab: Vec2::ZERO }
    }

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

    /// The user is a member of the voice group and may do something in the channel 2, where they are. 201 is there, too, and 202 in the channel 4.
    fn moderator(level: u8) -> App {
        let mut app = app();
        app.store.servers.iter_mut().filter(|server| server.id == 3).for_each(|server| server.permission = MEMBER);
        app.store.channels.iter_mut().filter(|channel| channel.id == 2).for_each(|channel| channel.permission = level);
        app.store.member_mut(202).unwrap().channel = Some(4);
        app
    }

    #[test]
    fn rights_in_one_channel_are_none_in_another() {
        let app = moderator(CHANNEL_ADMIN);
        let has = |items: Vec<menu::Item>, key: &str| shown(items).split(' ').any(|label| label.trim_end_matches('*') == t(key));
        assert!(has(member_menu(&app, 201), "forbid-voice") && has(member_menu(&app, 201), "kick-channel"));
        assert!(!has(member_menu(&app, 202), "forbid-voice") && !has(member_menu(&app, 202), "kick-channel") && !has(member_menu(&app, 202), "move-to-channel"));
        assert!(has(channel_menu(&app, 2), "broadcast") && has(channel_menu(&app, 2), "create-sub-channel"));
        assert!(!has(channel_menu(&app, 4), "broadcast") && !has(channel_menu(&app, 4), "create-sub-channel"));
    }

    #[test]
    fn only_the_staff_may_take_everybody_out() {
        let mut app = app();
        let keys = ["kick-channel-users-from-server", "kick-all-users-from-server"].map(t);
        let count = |items: Vec<menu::Item>| items.iter().filter(|item| keys.contains(&item.shown())).count();
        assert_eq!((count(channel_menu(&app, 2)), count(tree_menu(&app))), (0, 0));
        app.store.global_permission = STAFF;
        assert_eq!((count(channel_menu(&app, 2)), count(tree_menu(&app))), (2, 1));
        // Nobody is in the channel 8.
        assert_eq!(count(channel_menu(&app, 8)), 1);
    }

    #[test]
    fn channels_that_are_closed_or_full_cannot_be_joined_from_the_menu() {
        let mut app = moderator(MEMBER);
        let gray = format!("{}*", t("join-channel"));
        assert!(!shown(channel_menu(&app, 4)).starts_with(&gray));
        let change = |app: &mut App, change: fn(&mut Channel)| app.store.channels.iter_mut().filter(|channel| channel.id == 4).for_each(change);
        change(&mut app, |channel| channel.user_limit = 1);
        assert!(shown(channel_menu(&app, 4)).starts_with(&gray), "full");
        change(&mut app, |channel| (channel.user_limit, channel.visibility) = (0, Visibility::Readonly));
        assert!(shown(channel_menu(&app, 4)).starts_with(&gray), "closed");
        change(&mut app, |channel| channel.visibility = Visibility::Member);
        assert!(!shown(channel_menu(&app, 4)).starts_with(&gray));
        app.store.servers.iter_mut().filter(|server| server.id == 3).for_each(|server| server.permission = GUEST);
        app.store.channels.iter_mut().for_each(|channel| channel.permission = GUEST);
        assert!(shown(channel_menu(&app, 4)).starts_with(&gray), "for members");
    }

    /// Runs the item with this name.
    fn choose(app: &mut App, items: Vec<menu::Item>, key: &str) {
        let event = Event { ctx: eframe::egui::Context::default(), pos: Default::default(), rect: Rect::NOTHING, before: Rect::NOTHING, is_hover: false };
        items.iter().find(|item| item.shown() == t(key)).unwrap_or_else(|| panic!("{key}")).run(app, &event);
    }

    #[test]
    fn the_app_asks_before_somebody_is_moved_or_taken_out() {
        let mut app = moderator(CHANNEL_ADMIN);
        app.store.queue = vec![201, 203];
        let dialog = |app: &App| app.popups().filter_map(|(_, popup)| popup.dialog_text().map(str::to_owned)).last();
        let menu = queue_menu(&app, 203, 1);
        choose(&mut app, menu, "remove-from-queue");
        let name = app.store.member(203).unwrap().user.name.clone();
        assert_eq!(dialog(&app), Some(tf("confirm-remove-from-queue", &[&name])));
        let menu = queue_menu(&app, 203, 1);
        choose(&mut app, menu, "clear-queue");
        assert_eq!(dialog(&app), Some(t("confirm-clear-queue")));
        assert_eq!(app.store.queue, [201, 203]);

        app.store.channels.iter_mut().for_each(|channel| channel.permission = CHANNEL_ADMIN);
        let menu = member_menu(&app, 202);
        choose(&mut app, menu, "move-to-channel");
        assert_eq!(dialog(&app), Some(tf("confirm-move-members-to-channel", &["1"])));
        assert_eq!(app.store.member(202).unwrap().channel, Some(4));
        // The same when they are dragged.
        app.dragged = Some(dragged(vec![201, 203]));
        drop_members(&mut app, 4);
        assert_eq!(dialog(&app), Some(tf("confirm-move-members-to-channel", &["2"])));
        // Not into the channel where they are.
        app.dragged = Some(dragged(vec![201]));
        drop_members(&mut app, 2);
        assert_eq!(dialog(&app), Some(tf("confirm-move-members-to-channel", &["2"])));
    }

    #[test]
    fn a_dragged_row_follows_the_pointer() {
        use eframe::egui::{Event as Input, PointerButton, RawInput, pos2, vec2};
        let mut app = app();
        let ctx = eframe::egui::Context::default();
        let mut drag = |at: Pos2, is_first: bool| {
            let press = Input::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Default::default() };
            let events = if is_first { vec![Input::PointerMoved(at), press] } else { vec![Input::PointerMoved(at)] };
            let mut output = ctx.run_ui(RawInput { events, ..Default::default() }, |_| {
                let event = Event { ctx: ctx.clone(), pos: at, rect: Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 24.0)), before: Rect::NOTHING, is_hover: false };
                drag_members(&mut app, &event, vec![201], 2, false);
            });
            output.textures_delta.clear();
            app.dragged.as_ref().map(|dragged| (dragged.place, dragged.width))
        };
        assert_eq!(drag(pos2(30.0, 30.0), true), None);
        assert_eq!(drag(pos2(32.0, 31.0), false), None, "only a trembling hand");
        assert_eq!(drag(pos2(50.0, 60.0), false), Some((pos2(30.0, 50.0), 200.0)));
        assert_eq!(drag(pos2(15.0, 90.0), false), Some((pos2(-5.0, 80.0), 200.0)));
        assert!(app.dragged.as_ref().unwrap().view(&app).is_some());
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
