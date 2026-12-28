//! Old messages with one contact or in the current channel, with a search.

use std::collections::BTreeMap;

use super::{Popup, forms::FIELD};
use crate::{
    app::{App, Window},
    data::{Friend, FriendGroup, Id, Message, Relation, time},
    dom::{El, div, image, input, select},
    i18n::{t, tf},
    views::{self, markdown},
};

const DAY: i64 = 24 * 60 * 60;
/// Messages of one sender within five minutes stand under one name.
const GROUP_SECONDS: i64 = 5 * 60;
/// Main Service gives this many messages in one page, the newest ones first.
const PAGE_SIZE: usize = 100;
const RANGES: [(i64, &str); 3] = [(7, "chat-history-last-week"), (30, "chat-history-last-month"), (90, "chat-history-last-three-months")];

/// Which page of old messages the window asks for.
#[derive(Debug)]
pub struct Wanted {
    pub is_channel: bool,
    pub target: Id,
    /// The start of the day this many days ago, so that it stays the same while the window is open.
    pub since: i64,
    pub keyword: String,
    pub page: usize,
    /// Another channel has other messages.
    _place: Option<(Id, Id)>,
}

impl Wanted {
    pub fn of(app: &App, window: &Window) -> Self {
        let is_channel = window.is("channel");
        Self {
            is_channel,
            target: window.get("target") as Id,
            since: (time::now() / DAY - RANGES[window.get("range") as usize].0) * DAY,
            keyword: app.inputs.get(&window.key("keyword")).to_owned(),
            page: window.get("page").max(1) as usize,
            _place: app.store.server.filter(|_| is_channel).map(|server| (server, app.store.channel)),
        }
    }
}

pub fn prepare(window: &mut Window, id: Id) {
    window.set("target", i64::from(id));
    window.set("page", 1);
}

pub fn view(app: &App, window: &Window) -> El {
    let is_channel = window.is("channel");
    let target = window.get("target") as Id;
    let title = if is_channel {
        tf("chat-history-channel", &[&views::channel_name(&app.store.current_channel())])
    } else {
        let name = match app.store.friend(target) {
            Some(friend) if !friend.note.is_empty() => friend.note.clone(),
            _ => app.store.user_by_id(target).map(|user| user.name.clone()).unwrap_or_default(),
        };
        tf("chat-history-with", &[&name])
    };

    let range = window.get("range") as usize;
    let since = time::now() - RANGES[range].0 * DAY;
    let keyword = app.inputs.get(&window.key("keyword")).to_lowercase();
    let all: Vec<&Message> = if is_channel {
        if app.store.server.is_some() { app.store.messages.iter().collect() } else { Vec::new() }
    } else {
        app.store.direct_messages.iter().filter(|(with, _)| *with == target).map(|(_, message)| message).collect()
    };
    let found: Vec<&Message> = all.into_iter().filter(|message| message.at >= since && message.content.to_lowercase().contains(&keyword)).collect();
    let pages = found.len().div_ceil(PAGE_SIZE).max(1);
    let page = (window.get("page") as usize).clamp(1, pages);
    let end = found.len() - (page - 1) * PAGE_SIZE;
    let shown = &found[end.saturating_sub(PAGE_SIZE)..end];
    // The service searches and divides by itself.
    let read: Vec<&Message> = app.store.history.iter().flat_map(|history| &history.messages).collect();
    let (shown, page, pages) = if app.store.is_live() {
        let pages = app.store.history.as_ref().map_or(1, |history| history.total.div_ceil(PAGE_SIZE).max(1));
        (&read[..], window.get("page").max(1) as usize, pages)
    } else {
        (shown, page, pages)
    };

    div("popup-wrapper").child(
        div("popup-body").child(
            div("popup-content col").child(filters(window, is_channel, range)).child(
                div("flex flex-1 w-full min-h-0 bg-background border border-border")
                    .child(contacts(app, (!is_channel).then_some(target)))
                    .child(
                        div("flex flex-1 flex-col min-w-0 h-full")
                            .child(
                                div("flex items-center justify-between shrink-0 w-full h-[33px] bg-background-secondary border-b border-border")
                                    .child(div("ml-[10px]").text(title))
                                    .child(
                                        div("flex items-center justify-between w-[80px] h-[22px] p-[2px] mr-[7px] cursor-not-allowed opacity-50 border border-border-secondary hover:bg-hover")
                                            .title(t("soon"))
                                            .child(div("w-[16px] h-[16px] bg-[url('/Delete_ico.png')] bg-auto"))
                                            .child(div("").text(t("chat-history-delete"))),
                                    ),
                            )
                            .child(messages(shown).key(("messages", is_channel, target, page)))
                            .child(turn_page(page, pages)),
                    ),
            ),
        ),
    )
}

fn filters(window: &Window, is_channel: bool, range: usize) -> El {
    let search = |app: &mut App| {
        let (typed, applied) = (app.win().key("typed"), app.win().key("keyword"));
        let keyword = app.inputs.get(&typed).trim().to_owned();
        app.inputs.set(applied, keyword);
        app.win().set("page", 1);
    };
    let sources = vec![t("chat-history-current-contact"), t("chat-history-server-messages")];
    div("flex gap-[13px] items-center shrink-0 w-full h-[50px] py-[10px]")
        .child(
            div("flex flex-row gap-[13px]")
                .child(select("w-[100px] min-w-0!", sources, usize::from(is_channel), |app, index| {
                    app.win().set("channel", index as i64);
                    app.win().set("page", 1);
                }))
                .child(select("w-[100px] min-w-0!", RANGES.map(|(_, key)| t(key)).to_vec(), range, |app, index| {
                    app.win().set("range", index as i64);
                    app.win().set("page", 1);
                })),
        )
        .child(
            div("flex flex-row gap-[5px] items-center").child(div("whitespace-nowrap").text(t("chat-history-keyword"))).child(
                div("group relative input-box col")
                    .child(input(window.key("typed"), FIELD).class("w-[169px] pr-[26px]").enter(move |app, _| search(app)))
                    .child(
                        div("absolute right-[5px] top-1/2 -translate-y-1/2 w-[17px] h-[17px] cursor-pointer bg-[url('/channel/channel_search.png')] bg-cover bg-position-[0_0] group-hover:bg-position-[-17px_0]")
                            .click(move |app, _| search(app)),
                    ),
            ),
        )
}

/// Friends in their groups; people who are only strangers have no history here.
fn contacts(app: &App, selected: Option<Id>) -> El {
    let own = |id: Option<Id>| move |friend: &&Friend| !friend.is_blocked && friend.relation == Relation::Friend && friend.group == id;
    let friends = || app.store.friends.iter();
    let mut groups = vec![contact_group(app, "history-friends".into(), t("my-friends"), friends().filter(own(None)).collect(), selected)];
    groups.extend(app.store.friend_groups.iter().map(|FriendGroup { id, name }| contact_group(app, format!("history-{id}"), name.clone(), friends().filter(own(Some(*id))).collect(), selected)));
    groups.push(contact_group(app, "history-blocked".into(), t("blacklist"), friends().filter(|friend| friend.is_blocked).collect(), selected));
    div("shrink-0 w-[182px] h-full overflow-auto border-r border-border").child(div("flex flex-col p-[10px]").children(groups))
}

fn contact_group(app: &App, key: String, name: String, friends: Vec<&Friend>, selected: Option<Id>) -> El {
    let is_expanded = !app.collapsed.contains(&key);
    let head = div("flex gap-[2px] items-center h-[25px] p-[5px] cursor-pointer rounded-[3px] hover:bg-hover")
        .child(div("min-w-[14px] min-h-[14px] bg-[url('/channel/channelIcon.png')] bg-no-repeat bg-auto").class(if is_expanded { "bg-position-[-14px_0]" } else { "bg-position-[0_0]" }))
        .child(div("truncate").text(name))
        .child(div("").text(format!("({})", friends.len())))
        .click(move |app, _| app.toggle_collapsed(&key));
    let rows = friends.into_iter().map(|friend| {
        let id = friend.user.id;
        div("relative flex gap-[5px] items-center justify-start p-[5px] rounded-[3px]")
            .class(if selected == Some(id) { "bg-selected" } else { "hover:bg-hover" })
            .child(
                div("relative flex shrink-0")
                    .child(image(friend.user.avatar.clone(), "w-[30px] h-[30px]"))
                    .child(div("absolute top-0 left-0 z-1 w-[30px] h-[30px] bg-[url('/win_border.png')] bg-no-repeat bg-center bg-cover")),
            )
            .child(div("truncate").text(if friend.note.is_empty() { friend.user.name.clone() } else { friend.note.clone() }))
            .click(move |app, _| {
                app.win().set("channel", 0);
                app.win().set("target", i64::from(id));
                app.win().set("page", 1);
            })
    });
    div("flex flex-col").child(head).when(is_expanded, |el| el.child(div("ml-[20px]").children(rows)))
}

fn messages(messages: &[&Message]) -> El {
    // A date heading starts each day.
    let mut days: BTreeMap<String, Vec<Vec<&Message>>> = BTreeMap::new();
    for message in messages {
        let groups = days.entry(time::date(message.at)).or_default();
        let sender = |message: &Message| message.sender.as_ref().map(|sender| sender.id);
        match groups.last_mut() {
            Some(group) if sender(group[0]) == sender(message) && message.at - group[0].at <= GROUP_SECONDS => group.push(message),
            _ => groups.push(vec![message]),
        }
    }
    let line = || div("flex-1 h-0 border-t border-border");
    div("flex flex-1 flex-col items-center min-h-0 pt-[9px] overflow-y-auto")
        .when(days.is_empty(), |el| el.child(div("p-[13px] text-text-color-quinary").text(t("chat-history-empty"))))
        .children(days.into_iter().flat_map(|(date, groups)| {
            [
                div("flex shrink-0 gap-[10px] items-center w-[95%] h-[40px] text-text-color-quinary").child(line()).child(div("").text(date)).child(line()),
                div("flex shrink-0 flex-col gap-[5px] w-[95%] py-[10px]").children(groups.into_iter().map(group)),
            ]
        }))
}

fn group(messages: Vec<&Message>) -> El {
    let first = messages[0];
    let head = div("flex flex-row gap-[3px] items-center overflow-hidden")
        .children(first.sender.as_ref().map(|sender| {
            let id = sender.id;
            div("truncate cursor-pointer hover:underline text-text-username").text(sender.name.clone()).click(move |app, _| app.open(Popup::UserInfo(id)))
        }))
        .child(div("min-w-fit ml-[5px] text-text-color-quinary").text(time::date_and_clock(first.at)));
    div("flex flex-col gap-[3px] items-start justify-start min-w-0").child(head).children(messages.into_iter().map(|message| markdown::view(&message.content)))
}

fn turn_page(page: usize, pages: usize) -> El {
    // Column of the enabled and the disabled arrow in the picture.
    let arrow = |column: f32, is_enabled: bool, to: usize| {
        let picture = div("w-[11px] h-[11px] m-[7px] bg-[url('/btn_turn_page.png')] bg-no-repeat bg-auto").bg_pos(-11.0 * (column + if is_enabled { 0.0 } else { 4.0 }), 0.0);
        picture.when(is_enabled, |el| el.class("cursor-pointer").click(move |app, _| app.win().set("page", to as i64)))
    };
    div("flex shrink-0 gap-[5px] items-center justify-center h-[40px] py-[5px] px-[10px] bg-background-secondary border-t border-border")
        .child(arrow(0.0, page > 1, 1))
        .child(arrow(1.0, page > 1, page.saturating_sub(1)))
        .child(div("flex items-center justify-center w-[60px] h-[26px] bg-background border border-border").text(format!("{page}/{pages}")))
        .child(arrow(2.0, page < pages, page + 1))
        .child(arrow(3.0, page < pages, pages))
}
