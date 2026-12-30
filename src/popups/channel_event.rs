//! Who came, went and moved in the voice group.

use super::Popup;
use crate::{
    app::{App, Window},
    data::{ChannelEvent, EventKind, Id, permission, time},
    dom::{El, div, input},
    i18n::{t, tf},
    views::{
        self,
        menu::{Items, Menu, item},
        widgets::permission_icon,
    },
};

pub fn view(app: &App, window: &Window) -> El {
    let is_all = window.is("all");
    let here = app.store.channel;
    let query = app.inputs.get(&window.key("query")).to_lowercase();
    let is_wanted = |event: &&ChannelEvent| {
        let is_here = is_all || [event.from, event.to].contains(&Some(here));
        let member = &event.member;
        is_here && (member.user.name.to_lowercase().contains(&query) || member.display_name().to_lowercase().contains(&query))
    };
    let mut events: Vec<&ChannelEvent> = app.store.channel_events.iter().filter(is_wanted).collect();
    events.sort_by_key(|event| std::cmp::Reverse(event.at));

    let tab = |key: &str, is_open: bool, value: i64| div("event-tab").class_if(is_open, "selected").text(t(key)).click(move |app, _| app.win().set("all", value));
    let here = div("flex shrink-0 gap-[5px] items-center h-[28px] px-[15px] text-text-color-quaternary border-b border-b-event-line")
        .child(div("shrink-0 w-[16px] h-[16px] bg-[url('/mylocation.png')]"))
        .child(div("min-w-0 truncate").text(views::channel_name(&app.store.current_channel())));
    let list = div("event-list").key(("events", is_all)).children(events.into_iter().map(|event| row(app, event, is_all)));
    let tabs = div("flex shrink-0 items-end justify-center h-[43px] bg-[url('/channel/chnEventTop.png')] bg-size-[100%_100%]")
        .child(tab("current-channel", !is_all, 0))
        .child(div("w-px h-[20px] mb-[13px] bg-[url('/channel/spliter.png')]"))
        .child(tab("all-channel", is_all, 1));
    // A long placeholder makes the box wider.
    let search = div("search-box").child(div("search-icon")).child(
        div("flex flex-1 flex-col min-w-0 h-full")
            .child(div("shrink-0 h-0 px-[11px] overflow-hidden whitespace-nowrap invisible").text(t("search-placeholder")))
            .child(input(window.key("query"), "search-input w-0! min-w-full").placeholder(t("search-placeholder"))),
    );
    div("popup-wrapper")
        .child(tabs)
        .child(div("popup-body").child(div("flex flex-1 flex-col min-w-0 bg-card-background").when(!is_all, |el| el.child(here)).child(list)))
        .child(div("popup-footer h-[36px]").child(search))
}

/// What happened, seen from the current channel or from the whole voice group.
fn action(app: &App, event: &ChannelEvent, is_all: bool) -> (String, bool) {
    let name = |id: Option<Id>| id.and_then(|id| app.store.channel_by_id(id)).map(views::channel_name).unwrap_or_default();
    if !is_all {
        let is_in = event.kind == EventKind::Join || (event.kind == EventKind::Move && event.to == Some(app.store.channel));
        return (t(if is_in { "join-current-channel" } else { "leave-current-channel" }), is_in);
    }
    match event.kind {
        EventKind::Join => (t("join-current-server"), true),
        EventKind::Leave => (t("leave-current-server"), false),
        EventKind::Move => (tf("move-to-new-channel", &[&name(event.from), &name(event.to)]), true),
    }
}

fn row(app: &App, event: &ChannelEvent, is_all: bool) -> El {
    let member = &event.member;
    let (id, level) = (member.user.id, member.permission);
    let (text, is_in) = action(app, event, is_all);
    // Each row has its own columns. The hidden words make them as wide as those of the other rows.
    let words = ["join-current-channel", "leave-current-channel"].map(|key| div("whitespace-nowrap").text(t(key)));
    let action = div("flex flex-col min-w-0")
        .class(if is_in { "text-status-join" } else { "text-status-leave" })
        .title(text.clone())
        .child(div("truncate").text(text))
        .when(!is_all, |el| el.child(div("h-0 overflow-hidden invisible").children(words)));
    div("event-row cursor-pointer hover:bg-hover")
        .class(if is_all { "grid-cols-[144.5px_minmax(0,1fr)_auto]" } else { "grid-cols-[minmax(99.5px,1fr)_minmax(96px,max-content)_auto]" })
        .child(
            div("flex gap-[3px] items-center min-w-0")
                .child(permission_icon(member.user.gender, member.permission))
                .child(div("min-w-0 truncate").text(member.display_name())),
        )
        .child(action)
        .child(div("text-text-color-quinary").title(time::date_and_clock(event.at)).text(time::clock(event.at)))
        .menu(move |app, event| {
            let own = app.store.level_in(app.store.channel);
            let can_kick = id != app.store.user.id && level < own && own >= permission::SERVER_ADMIN;
            let items = Items::default()
                .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
                .add_if(can_kick, item("kick-server", move |app, _| app.open(Popup::KickFromServer(id))))
                .add_if(can_kick, item("block", move |app, _| app.open(Popup::BlockMember(id))))
                .build();
            app.win().menu = Some(Menu::at_pointer(event, items));
        })
}
