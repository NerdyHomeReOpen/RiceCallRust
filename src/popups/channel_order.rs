//! Changes the order of the channels. Nothing moves in the voice group before the user confirms.

use super::{Popup, button, button_if};
use crate::{
    app::{App, Draft, Window, close},
    data::{Channel, Id, Visibility},
    dom::{El, div},
    i18n::t,
};

pub fn prepare(app: &App, window: &mut Window) {
    window.draft = Draft::Order(app.store.channels.iter().map(|channel| channel.id).collect());
}

/// The channels in the order of the draft; new ones come last and deleted ones are left out.
fn ordered<'a>(app: &'a App, order: &[Id]) -> Vec<&'a Channel> {
    let mut channels: Vec<&Channel> = app.store.channels.iter().collect();
    channels.sort_by_key(|channel| order.iter().position(|id| *id == channel.id).unwrap_or(usize::MAX));
    channels
}

/// Channels that stand beside `category`'s children, without the lobby.
fn siblings<'a>(channels: &[&'a Channel], category: Option<Id>) -> Vec<&'a Channel> {
    channels.iter().copied().filter(|channel| channel.category == category && !channel.is_lobby).collect()
}

/// Puts the channel at `to` among its siblings.
fn move_channel(app: &mut App, id: Id, to: usize) {
    let Draft::Order(order) = &app.win().draft else { return };
    let order = order.clone();
    let channels = ordered(app, &order);
    let Some(category) = channels.iter().find(|channel| channel.id == id).map(|channel| channel.category) else { return };
    let mut group: Vec<Id> = siblings(&channels, category).iter().map(|channel| channel.id).collect();
    let mut all: Vec<Id> = channels.iter().map(|channel| channel.id).collect();
    let places: Vec<usize> = (0..all.len()).filter(|place| group.contains(&all[*place])).collect();
    group.retain(|other| *other != id);
    group.insert(to.min(group.len()), id);
    for (place, id) in places.into_iter().zip(group) {
        all[place] = id;
    }
    app.win().draft = Draft::Order(all);
}

pub fn view(app: &App, window: &Window) -> El {
    let Draft::Order(order) = &window.draft else { return div("popup-wrapper") };
    let channels = ordered(app, order);
    let selected = channels.iter().copied().find(|channel| i64::from(channel.id) == window.get("selected"));
    let is_changed = channels.iter().zip(&app.store.channels).any(|(new, old)| new.id != old.id);

    let id = selected.map_or(0, |channel| channel.id);
    let group = siblings(&channels, selected.and_then(|channel| channel.category));
    let place = group.iter().position(|channel| channel.id == id);
    let last = group.len().saturating_sub(1);
    let can_rise = place.is_some_and(|place| place > 0);
    let can_sink = place.is_some_and(|place| place < last);
    let at = place.unwrap_or(0);
    let can_add = selected.is_none_or(|channel| channel.category.is_none());
    let parent = selected.map(|channel| channel.id);

    div("popup-wrapper")
        .child(
            div("z-1 flex justify-between shrink-0 w-full px-[5px] py-[8px] bg-[url('/channel/chn_toolbar_bg.png')]")
                .child(tool("create", "bg-[url('/channel/channel_add.png')]", can_add, move |app| app.open(Popup::CreateChannel(parent))))
                .child(tool("change-name", "bg-[url('/channel/channel_rename.png')]", parent.is_some(), move |app| app.open(Popup::EditChannelName(id))))
                .child(tool("delete", "bg-[url('/channel/channel_delete.png')]", parent.is_some(), move |app| app.open(Popup::delete_channel(app, id))))
                .child(tool("move-up", "bg-[url('/channel/channel_up.png')]", can_rise, move |app| move_channel(app, id, at - 1)))
                .child(tool("move-down", "bg-[url('/channel/channel_down.png')]", can_sink, move |app| move_channel(app, id, at + 1)))
                .child(tool("move-top", "bg-[url('/channel/channel_head.png')]", can_rise, move |app| move_channel(app, id, 0)))
                .child(tool("move-bottom", "bg-[url('/channel/channel_end.png')]", can_sink, move |app| move_channel(app, id, last))),
        )
        .child(div("popup-body").child(div("flex flex-col justify-start w-full h-full overflow-y-auto").children(siblings(&channels, None).into_iter().enumerate().flat_map(|(index, channel)| {
            let children = siblings(&channels, Some(channel.id)).into_iter().enumerate().map(|(index, inner)| row(inner, index, id, true));
            std::iter::once(row(channel, index, id, false)).chain(children).collect::<Vec<_>>()
        }))))
        .child(
            div("popup-footer")
                .child(button_if(is_changed, "confirm", |app, _| {
                    if let Draft::Order(order) = std::mem::take(&mut app.win().draft) {
                        app.store.order_channels(&order);
                    }
                    app.close();
                }))
                .child(button("cancel", close)),
        )
}

fn tool(key: &str, picture: &'static str, is_enabled: bool, act: impl FnOnce(&mut App) + 'static) -> El {
    div("flex px-[8px] py-[5px] cursor-pointer border border-transparent hover:bg-surface-light-hover hover:border-border active:bg-surface-light-active")
        .class_if(!is_enabled, "disabled")
        .child(div("w-[16px] h-[16px] mr-[5px] bg-position-[0_0] bg-auto bg-no-repeat").class(picture))
        .text(t(key))
        .when(is_enabled, |el| el.click(move |app, _| act(app)))
}

fn row(channel: &Channel, index: usize, selected: Id, is_inner: bool) -> El {
    let id = channel.id;
    let picture = match channel.visibility {
        Visibility::Public => "bg-position-[-14px_0]",
        Visibility::Member => "bg-position-[-14px_-14px]",
        Visibility::Private => "bg-position-[-28px_-14px]",
        Visibility::Readonly => "bg-position-[-42px_-14px]",
    };
    div("relative flex shrink-0 gap-[2px] items-center h-[25px] py-[2px] pr-[20px] mr-[5px] hover:bg-hover")
        .class(if is_inner { "pl-[25px]" } else { "pl-[10px]" })
        .class_if(id == selected, "bg-selected")
        .child(div("min-w-[14px] min-h-[14px] cursor-pointer bg-[url('/channel/channelIcon.png')] bg-no-repeat bg-auto").class(picture))
        .child(div("flex overflow-hidden text-text-color-secondary whitespace-nowrap").text(channel.name.clone()).child(div("ml-[5px] text-text-warning").text(format!("({index})"))))
        .click(move |app, _| app.win().set("selected", if id == selected { 0 } else { i64::from(id) }))
}
