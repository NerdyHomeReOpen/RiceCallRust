//! Who came, went and moved in the voice group.

use super::{Popup, parts::search};
use crate::{
    app::{App, Window},
    data::{ChannelEvent, EventKind, Id, time},
    dom::{El, div},
    i18n::{t, tf},
    views::{
        self,
        menu::{Items, Menu, item},
        server::Rights,
        widgets::permission_icon,
    },
};

pub fn view(app: &App, window: &Window) -> El {
    let is_all = window.is("all");
    let here = app.store.channel;
    let query = app.inputs.get(&window.key("query")).to_lowercase();
    let is_wanted = |event: &&ChannelEvent| {
        let is_here = is_all || [event.from, event.to].contains(&Some(here));
        let member = app.store.member(event.member);
        is_here && member.is_some_and(|member| member.user.name.to_lowercase().contains(&query) || member.display_name().to_lowercase().contains(&query))
    };
    let mut events: Vec<&ChannelEvent> = app.store.channel_events.iter().filter(is_wanted).collect();
    events.sort_by_key(|event| std::cmp::Reverse(event.at));

    let tab = |key: &str, is_open: bool, value: i64| {
        div("relative z-1 flex items-center justify-center p-[8px] text-center cursor-pointer")
            .class(if is_open { "text-text-color-quaternary translate-y-[-1px]" } else { "text-text-color-quinary" })
            .text(t(key))
            .when(is_open, |el| el.child(div("absolute top-[24px] min-w-[70px] min-h-[20px] bg-[url('/channel/switch_arrow.svg')] bg-no-repeat bg-position-[0_0] bg-auto")))
            .click(move |app, _| app.win().set("all", value))
    };
    div("popup-wrapper")
        .child(
            div("flex flex-1 items-center justify-center w-full max-h-[45px] border-b border-border")
                .child(tab("current-channel", !is_all, 0))
                .child(div("min-w-[2px] min-h-[16px] bg-[url('/icon_v_split.svg')] bg-no-repeat bg-position-[0_0] bg-auto"))
                .child(tab("all-channel", is_all, 1)),
        )
        .child(
            div("popup-body").child(
                div("flex flex-col w-full overflow-y-auto")
                    .key(("events", is_all))
                    .when(!is_all, |el| {
                        el.child(
                            div("sticky top-0 z-1 flex items-center justify-start shrink-0 py-[5px] px-[15px] text-text-color-quaternary bg-popup-background border-b border-text-color-octonary")
                                .child(div("w-[16px] min-w-[16px] h-[16px] min-h-[16px] mr-[4px] bg-[url('/mylocation.svg')] bg-no-repeat bg-auto"))
                                .text(views::channel_name(&app.store.current_channel())),
                        )
                    })
                    .children(events.into_iter().map(|event| row(app, event, is_all))),
            ),
        )
        .child(div("popup-footer").child(search(window, "query")))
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
    let Some(member) = app.store.member(event.member) else { return div("") };
    let id = event.member;
    let (text, is_in) = action(app, event, is_all);
    div("flex flex-row gap-[5px] items-center justify-between shrink-0 py-[5px] px-[15px] cursor-pointer border-b border-text-color-octonary hover:bg-hover")
        .child(
            div("flex flex-row items-center w-[200px] shrink-0 overflow-hidden")
                .child(permission_icon(member.user.gender, member.permission))
                .child(
                    div("pl-[5px] truncate")
                        .class(if member.nickname.is_some() { "text-text-nickname" } else { "text-text-color-quaternary" })
                        .text(member.display_name()),
                ),
        )
        .child(div("flex-1 truncate text-left").class(if is_in { "text-status-join" } else { "text-status-leave" }).title(text.clone()).text(text))
        .child(div("text-text-color-quaternary").title(time::date_and_clock(event.at)).text(time::clock(event.at)))
        .menu(move |app, event| {
            let can_kick = Rights::over(app, id).can_kick_from_server;
            let items = Items::default()
                .add(item("view-profile", move |app, _| app.open(Popup::UserInfo(id))))
                .add_if(can_kick, item("kick-server", move |app, _| app.open(Popup::KickFromServer(id))))
                .add_if(can_kick, item("block", move |app, _| app.open(Popup::BlockMember(id))))
                .build();
            app.win().menu = Some(Menu::at_pointer(event, items));
        })
}
