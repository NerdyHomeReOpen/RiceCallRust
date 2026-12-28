//! Changes the order of the channels. Nothing moves in the voice group before the user confirms.

use super::{Popup, button, button_if};
use crate::{
    app::{App, Draft, Window, close},
    data::{Channel, Id, Visibility},
    dom::{El, Event, div},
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

/// Every channel but the lobby, with its number and whether it is in a category. A channel that moves takes the number of its new place.
fn rows<'a>(channels: &[&'a Channel]) -> Vec<(&'a Channel, u32, bool)> {
    let numbered = |category: Option<Id>| {
        let siblings = siblings(channels, category);
        let mut numbers: Vec<u32> = siblings.iter().map(|channel| channel.order).collect();
        numbers.sort_unstable();
        siblings.into_iter().zip(numbers).map(move |(channel, number)| (channel, number, category.is_some()))
    };
    numbered(None).flat_map(|row| std::iter::once(row).chain(numbered(Some(row.0.id)))).collect()
}

/// Whether there is something to save: the numbers of the service count from 0 without a gap after that.
fn is_changed(channels: &[&Channel]) -> bool {
    let place = |channel: &Channel| siblings(channels, channel.category).iter().position(|other| other.id == channel.id);
    rows(channels).into_iter().any(|(channel, _, _)| place(channel) != Some(channel.order as usize))
}

pub fn view(app: &App, window: &Window) -> El {
    let Draft::Order(order) = &window.draft else { return div("popup-wrapper") };
    let channels = ordered(app, order);
    let selected = channels.iter().copied().find(|channel| i64::from(channel.id) == window.get("selected"));

    let id = selected.map_or(0, |channel| channel.id);
    let group = siblings(&channels, selected.and_then(|channel| channel.category));
    let place = group.iter().position(|channel| channel.id == id);
    let last = group.len().saturating_sub(1);
    let can_rise = place.is_some_and(|place| place > 0);
    let can_sink = place.is_some_and(|place| place < last);
    let at = place.unwrap_or(0);
    let can_add = selected.is_none_or(|channel| channel.category.is_none());
    let parent = selected.map(|channel| channel.id);

    let tools = div("flex shrink-0 flex-wrap items-center min-h-[40px] py-[5px] pl-[6px] frame-[dialog_body_bg.png,5_fill]")
        .child(tool("create", "channel/channel_add.png", can_add, move |app| app.open(Popup::CreateChannel(parent))))
        .child(tool("change-name", "channel/channel_rename.png", parent.is_some(), move |app| app.open(Popup::EditChannelName(id))))
        .child(tool("delete", "channel/channel_delete.png", parent.is_some(), move |app| app.open(Popup::delete_channel(app, id))))
        .child(tool("move-up", "channel/channel_up.png", can_rise, move |app| move_channel(app, id, at - 1)))
        .child(tool("move-down", "channel/channel_down.png", can_sink, move |app| move_channel(app, id, at + 1)))
        .child(tool("move-top", "channel/channel_head.png", can_rise, move |app| move_channel(app, id, 0)))
        .child(tool("move-bottom", "channel/channel_end.png", can_sink, move |app| move_channel(app, id, last)));
    let save = |app: &mut App, _: &Event| {
        if let Draft::Order(order) = std::mem::take(&mut app.win().draft) {
            app.store.order_channels(&order);
        }
        app.close();
    };
    div("popup-wrapper")
        .child(tools)
        .child(div("shrink-0 h-px bg-popup-box-border"))
        .child(div("flex flex-1 flex-col min-h-0 overflow-y-auto bg-popup-page").children(rows(&channels).into_iter().map(|(channel, number, is_inner)| row(channel, number, id, is_inner))))
        .child(div("popup-footer small").child(button_if(is_changed(&channels), "confirm", save)).child(button("cancel", close)))
}

fn tool(key: &str, picture: &'static str, is_enabled: bool, act: impl FnOnce(&mut App) + 'static) -> El {
    div("tool-button h-[30px]")
        .class_if(!is_enabled, "disabled")
        .child(div("w-[16px] h-[16px] bg-no-repeat").bg_image(picture))
        .child(div("").text(t(key)))
        .when(is_enabled, |el| el.click(move |app, _| act(app)))
}

fn row(channel: &Channel, number: u32, selected: Id, is_inner: bool) -> El {
    let id = channel.id;
    let picture = match channel.visibility {
        Visibility::Public => "bg-position-[-14px_0]",
        Visibility::Member => "bg-position-[-14px_-14px]",
        Visibility::Private => "bg-position-[-28px_-14px]",
        Visibility::Readonly => "bg-position-[-42px_-14px]",
    };
    div("relative flex shrink-0 gap-[2px] items-center h-[25px] py-[2px] pr-[20px] cursor-default")
        .class(if is_inner { "pl-[25px]" } else { "pl-[10px]" })
        .class(if id == selected { "bg-list-selected" } else { "hover:bg-list-hover" })
        .child(div("min-w-[14px] min-h-[14px] cursor-pointer bg-[url('/channel/channelIcon.png')] bg-no-repeat").class(picture))
        .child(
            div("flex overflow-hidden text-text-color-secondary whitespace-nowrap")
                .child(div("").text(channel.name.clone()))
                .child(div("ml-[5px] text-text-warning").text(format!("({number})"))),
        )
        .click(move |app, _| app.win().set("selected", if id == selected { 0 } else { i64::from(id) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_channel_takes_the_number_of_its_new_place() {
        let channel = |id: Id, category: Option<Id>, order: u32| Channel { id, category, order, ..Default::default() };
        let (lobby, a, b, c, d) = (Channel { is_lobby: true, ..channel(1, None, 0) }, channel(2, None, 1), channel(3, None, 2), channel(4, Some(3), 0), channel(5, Some(3), 1));
        let numbers = |channels: &[&Channel]| rows(channels).into_iter().map(|(channel, number, is_inner)| (channel.id, number, is_inner)).collect::<Vec<_>>();
        assert_eq!(numbers(&[&lobby, &a, &b, &c, &d]), [(2, 1, false), (3, 2, false), (4, 0, true), (5, 1, true)]);
        assert_eq!(numbers(&[&lobby, &b, &a, &d, &c]), [(3, 1, false), (5, 0, true), (4, 1, true), (2, 2, false)]);
    }

    #[test]
    fn there_is_something_to_save_until_the_numbers_count_from_zero() {
        let channel = |id: Id, order: u32| Channel { id, order, ..Default::default() };
        let (a, b) = (channel(1, 0), channel(2, 1));
        assert!(!is_changed(&[&a, &b]));
        assert!(is_changed(&[&b, &a]));
        assert!(is_changed(&[&channel(1, 1), &channel(2, 2)]));
    }
}
