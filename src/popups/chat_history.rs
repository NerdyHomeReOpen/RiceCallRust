//! Old messages with one contact or in the current channel, with a search.

use super::Popup;
use crate::{
    app::{App, Window},
    data::{Friend, FriendGroup, Id, Message, Relation, time},
    dom::{El, div, image, input, select},
    i18n::{t, tf},
    views::{self, markdown},
};

const DAY: i64 = 24 * 60 * 60;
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
    } else if target == 0 {
        String::new()
    } else {
        let name = match app.store.friend(target) {
            Some(friend) if !friend.note.is_empty() => friend.note.clone(),
            _ => app.store.user_by_id(target).map(|user| user.name.clone()).unwrap_or_default(),
        };
        tf("chat-history-with", &[&name])
    };

    let range = window.get("range") as usize;
    let wanted = window.get("page").max(1) as usize;
    // The service searches and divides by itself.
    let (shown, page, pages) = match &app.store.history {
        Some(history) => (history.messages.iter().collect(), wanted, history.total.div_ceil(history.page_size.max(1)).max(1)),
        None if app.store.is_live() => (Vec::new(), 1, 1),
        None => own_page(app, window, wanted),
    };
    let missing = div("button disabled shrink-0 gap-[5px] min-w-0 h-[22px] px-[3px]")
        .child(div("w-[16px] h-[16px] bg-[url('/Delete_ico.png')]"))
        .child(div("").text(t("chat-history-delete")));
    div("popup-wrapper").child(
        div("flex flex-1 flex-col min-h-0 pb-[2px] frame-[dialog_body_bg2.png,5_fill]").child(filters(window, is_channel, range)).child(
            div("flex flex-1 min-h-0")
                .child(contacts(app, window, (!is_channel).then_some(target)).w(sidebar_width(window)))
                // Lies on the border of the list.
                .child(div("resize-handle min-w-px -ml-px").drag(|app, event| app.win().set("sidebar", event.pos.x.clamp(200.0, 400.0).round() as i64)))
                .child(
                    div("flex flex-1 flex-col min-w-0")
                        .child(
                            div("flex shrink-0 gap-[10px] items-start justify-between h-[29px] pt-[3px] px-[10px] bg-history-title border-b border-b-history-content-line")
                                .child(div("min-w-0 truncate leading-[22px]").text(title))
                                .child(missing),
                        )
                        .child(messages(&shown).key(("messages", is_channel, target, page)))
                        .child(
                            div("flex shrink-0 gap-[5px] items-start h-[33px] pt-[8px] px-[5px] bg-popup-box-title border-t border-t-history-content-line")
                                .child(div("leading-[20px]").text(format!("{page}/{pages}")))
                                .child(div("flex flex-1 justify-center min-w-0").child(page_buttons(page, pages))),
                        ),
                ),
        ),
    )
}

fn sidebar_width(window: &Window) -> f32 {
    match window.get("sidebar") {
        0 => 252.0,
        width => width as f32,
    }
}

/// What the window shows of the messages that the program has itself: they, the page and the number of pages.
fn own_page<'a>(app: &'a App, window: &Window, page: usize) -> (Vec<&'a Message>, usize, usize) {
    let target = window.get("target") as Id;
    let since = time::now() - RANGES[window.get("range") as usize].0 * DAY;
    let keyword = app.inputs.get(&window.key("keyword")).to_lowercase();
    let all: Vec<&Message> = if window.is("channel") {
        if app.store.server.is_some() { app.store.messages.iter().collect() } else { Vec::new() }
    } else {
        app.store.direct_messages.iter().filter(|(with, _)| *with == target).map(|(_, message)| message).collect()
    };
    let found: Vec<&Message> = all.into_iter().filter(|message| message.at >= since && message.content.to_lowercase().contains(&keyword)).collect();
    let pages = found.len().div_ceil(PAGE_SIZE).max(1);
    let page = page.min(pages);
    let end = found.len() - (page - 1) * PAGE_SIZE;
    (found[end.saturating_sub(PAGE_SIZE)..end].to_vec(), page, pages)
}

fn filters(window: &Window, is_channel: bool, range: usize) -> El {
    let search = |app: &mut App| {
        let (typed, applied) = (app.win().key("typed"), app.win().key("keyword"));
        let keyword = app.inputs.get(&typed).trim().to_owned();
        app.inputs.set(applied, keyword);
        app.win().set("page", 1);
    };
    let choice = |options: Vec<String>, selected: usize, name: &'static str| {
        select("w-[130px]! tall", options, selected, move |app, index| {
            app.win().set(name, index as i64);
            app.win().set("page", 1);
        })
    };
    div("flex shrink-0 gap-[10px] h-[41px] pt-[10px] px-[5px] border-b border-b-history-line")
        .child(choice(vec![t("chat-history-current-contact"), t("chat-history-server-messages")], usize::from(is_channel), "channel"))
        .child(choice(RANGES.map(|(_, key)| t(key)).to_vec(), range, "range"))
        .child(div("pr-[6px] ml-[20px] leading-[25px] whitespace-nowrap").text(t("chat-history-keyword")))
        .child(
            div("field flex shrink-0 gap-[4px] items-center w-[160px] h-[24px] pl-[4px]")
                .child(input(window.key("typed"), "flex-1 min-w-0 h-full").enter(move |app, _| search(app)))
                .child(
                    div("flex shrink-0 items-center justify-center w-[24px] h-[22px] cursor-pointer before:w-[16px] before:h-[16px] before:bg-[url('/icon_search.png')] before:bg-position-[0_0] hover:before:bg-position-[-16px_0]")
                        .click(move |app, _| search(app)),
                ),
        )
}

/// Friends in their groups; people who are only strangers have no history here.
fn contacts(app: &App, window: &Window, selected: Option<Id>) -> El {
    let own = |id: Option<Id>| move |friend: &&Friend| !friend.is_blocked && friend.relation == Relation::Friend && friend.group == id;
    let friends = || app.store.friends.iter();
    let mut groups = vec![contact_group(window, MY_FRIENDS, t("my-friends"), friends().filter(own(None)).collect(), selected)];
    groups.extend(app.store.friend_groups.iter().map(|FriendGroup { id, name }| contact_group(window, *id, name.clone(), friends().filter(own(Some(*id))).collect(), selected)));
    groups.push(contact_group(window, BLOCKED, t("blacklist"), friends().filter(|friend| friend.is_blocked).collect(), selected));
    div("shrink-0 pt-[5px] overflow-y-auto bg-popup-page border-r border-r-history-line").children(groups)
}

/// Stand for the two groups that every user has.
const MY_FRIENDS: Id = 0;
const BLOCKED: Id = Id::MAX;

/// All groups are open when the window opens; `window.chosen` has those that the user closed since.
fn contact_group(window: &Window, group: Id, name: String, friends: Vec<&Friend>, selected: Option<Id>) -> El {
    let is_expanded = !window.chosen.contains(&group);
    let head = div("friend-item flex gap-[2px] items-center h-[25px] px-[5px] cursor-pointer")
        .child(div("shrink-0 w-[14px] h-[14px] bg-[url('/channel/channelIcon.png')] bg-no-repeat").class(if is_expanded { "bg-position-[-14px_0]" } else { "bg-position-[0_0]" }))
        .child(div("min-w-0 truncate").text(name))
        .child(div("").text(format!("({})", friends.len())))
        .click(move |app, _| {
            let closed = &mut app.win().chosen;
            match closed.iter().position(|other| *other == group) {
                Some(place) => drop(closed.remove(place)),
                None => closed.push(group),
            }
        });
    let rows = friends.into_iter().map(|friend| {
        let id = friend.user.id;
        div("friend-item flex gap-[4px] items-center h-[32px] pr-[5px] pl-[43px] cursor-pointer")
            .class_if(selected == Some(id), "selected")
            .child(image(friend.user.avatar.clone(), "shrink-0 w-[22px] h-[22px]"))
            .child(div("min-w-0 truncate").text(if friend.note.is_empty() { friend.user.name.clone() } else { friend.note.clone() }))
            .click(move |app, _| {
                app.win().set("channel", 0);
                app.win().set("target", i64::from(id));
                app.win().set("page", 1);
            })
    });
    div("flex shrink-0 flex-col").child(head).when(is_expanded, |el| el.children(rows))
}

fn messages(messages: &[&Message]) -> El {
    // A date heading starts each day.
    let days = messages.chunk_by(|a, b| time::date(a.at) == time::date(b.at)).flat_map(|day| {
        let date = tf("chat-history-date", &[&time::date(day[0].at).replace('-', "/")]);
        [
            div("flex shrink-0 items-end h-[39px] pb-[3px] pl-[7px] mb-[3px] font-bold leading-[20px] text-text-popup-name border-b border-b-history-line").text(date),
            div("flex shrink-0 flex-col gap-[5px]").children(day.iter().map(|message| message_item(message))),
        ]
    });
    div("flex flex-1 flex-col min-h-0 px-[10px] pb-[10px] overflow-x-hidden overflow-y-scroll bg-popup-page")
        .when(messages.is_empty(), |el| el.child(div("p-[13px] text-text-color-quinary text-center").text(t("chat-history-empty"))))
        .children(days)
}

fn message_item(message: &Message) -> El {
    let name = message.sender.as_ref().map(|sender| {
        let id = sender.id;
        div("min-w-0 truncate text-text-color-quaternary cursor-pointer hover:underline").text(sender.name.clone()).click(move |app, _| app.open(Popup::UserInfo(id)))
    });
    div("flex flex-col gap-[6px] pt-[4px] pr-[10px] pb-[7px] pl-[12px] hover:bg-history-message-hover")
        .child(div("flex gap-[10px] leading-[16px] select-text").children(name).child(div("shrink-0 text-text-message-time").text(time::minute(message.at))))
        .child(markdown::view(&message.content))
}

/// The numbers beside the page that is shown, and arrows to the pages before and after it.
fn page_buttons(page: usize, pages: usize) -> El {
    // The arrows of the picture stand side by side, and after them the same ones in grey.
    let arrow = |place: f32, is_enabled: bool, to: usize| {
        let picture = div("w-[11px] h-[11px] bg-[url('/btn_turn_page.png')]").bg_pos(-11.0 * (place + if is_enabled { 0.0 } else { 4.0 }), 0.0);
        let button = div("flex shrink-0 items-center justify-center w-[20px] h-[20px]").child(picture);
        button.when(is_enabled, |el| el.class("cursor-pointer").click(move |app, _| app.win().set("page", to as i64)))
    };
    let numbers = numbers(page, pages).map(|number| {
        div("w-[40px] min-w-fit h-[20px] leading-[20px] text-center cursor-pointer")
            .class(if number == page { "text-title-color bg-main-color" } else { "text-text-color hover:bg-history-page-hover" })
            .text(number.to_string())
            .click(move |app, _| app.win().set("page", number as i64))
    });
    div("flex gap-[5px] items-center min-w-0")
        .child(arrow(0.0, page > 1, 1))
        .child(arrow(1.0, page > 1, page.saturating_sub(1)))
        .children(numbers)
        .child(arrow(2.0, page < pages, page + 1))
        .child(arrow(3.0, page < pages, pages))
}

/// The pages that have a button: up to five, with the shown one in the middle where that is possible.
fn numbers(page: usize, pages: usize) -> std::ops::RangeInclusive<usize> {
    const MOST: usize = 5;
    let first = page.saturating_sub(MOST / 2).min((pages + 1).saturating_sub(MOST)).max(1);
    first..=(first + MOST - 1).min(pages)
}

#[cfg(test)]
mod tests {
    #[test]
    fn five_pages_around_the_shown_one_have_a_button() {
        let pages = |page, pages| super::numbers(page, pages).collect::<Vec<_>>();
        assert_eq!(pages(1, 1), [1]);
        assert_eq!(pages(2, 3), [1, 2, 3]);
        assert_eq!(pages(1, 9), [1, 2, 3, 4, 5]);
        assert_eq!(pages(6, 9), [4, 5, 6, 7, 8]);
        assert_eq!(pages(9, 9), [5, 6, 7, 8, 9]);
    }
}
