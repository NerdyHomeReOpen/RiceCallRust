//! Small pieces that several screens share.

use super::menu::{CardKind, show_card};
use crate::{
    app::{App, Window},
    data::{Gender, User},
    dom::{El, Event, div, image},
    i18n::t,
};

pub fn vip_icon(level: u32) -> El {
    div("vip-icon shrink-0").bg_pos(-14.0 * (level.clamp(1, 5) - 1) as f32, 0.0)
}

/// The helmet that shows gender and permission level.
pub fn permission_icon(gender: Gender, level: u8) -> El {
    let picture = match gender {
        Gender::Male => "permission-male",
        Gender::Female => "permission-female",
    };
    div(picture).bg_pos(-14.0 * f32::from(level.max(1) - 1), 0.0)
}

/// `usergrade.svg` has 5 columns of 15 px cells; levels above 56 use the last one.
pub fn level_icon(user: &User, has_title: bool) -> El {
    let cell = user.level.clamp(1, 56) - 1;
    let title = format!("{}: {}, {}: {}, {}: {}", t("level"), user.level, t("xp"), user.xp, t("required-xp"), user.required_xp.saturating_sub(user.xp));
    div("w-[15px] min-w-[15px] h-[15px] min-h-[15px] bg-[url('/usergrade.svg')] bg-no-repeat")
        .bg_pos(-15.0 * (cell % 5) as f32, -15.0 * (cell / 5) as f32)
        .when(has_title, |el| el.title(title))
}

pub fn badge_list(user: &User, max: usize) -> El {
    badges(user, max, "flex gap-[2px]")
}

pub fn badge_grid(user: &User, max: usize) -> El {
    badges(user, max, "flex flex-wrap gap-[2px] w-full")
}

fn badges(user: &User, max: usize, classes: &'static str) -> El {
    let id = user.id;
    div(classes).children(
        user.badges.iter().take(max).enumerate().map(|(index, badge)| image(badge.icon, "w-[16px] h-[16px] shrink-0").hover(show_card(CardKind::Badge(id, index)))),
    )
}

/// A button of a title bar: a sprite with a normal, a hovered and a pressed picture side by side.
pub fn title_button(classes: &'static str, act: impl FnOnce(&mut App, &Event) + 'static) -> El {
    div(classes).click(act)
}

/// `input[type=checkbox]` of the App.
pub fn checkbox(is_checked: bool, act: impl FnOnce(&mut App, &Event) + 'static) -> El {
    let classes = if is_checked {
        "min-w-[18px] w-[18px] h-[18px] cursor-pointer bg-[url('/ctrl/checkbox_icon.svg')] bg-[position:0_-18px] hover:bg-[position:-18px_-18px]"
    } else {
        "min-w-[18px] w-[18px] h-[18px] cursor-pointer bg-[url('/ctrl/checkbox_icon.svg')] bg-[position:0_0] hover:bg-[position:-18px_0]"
    };
    div(classes).click(act)
}

/// `input[type=radio]` of the App.
pub fn radio(is_checked: bool, act: impl FnOnce(&mut App, &Event) + 'static) -> El {
    let classes = if is_checked {
        "min-w-[18px] w-[18px] h-[18px] cursor-pointer bg-[url('/ctrl/radiobox_icon.svg')] bg-[position:0_-18px] hover:bg-[position:-18px_-18px]"
    } else {
        "min-w-[18px] w-[18px] h-[18px] cursor-pointer bg-[url('/ctrl/radiobox_icon.svg')] bg-[position:0_0] hover:bg-[position:-18px_0]"
    };
    div(classes).click(act)
}

/// The search bar and lists use this for a text that a field holds.
pub fn query(app: &App, window: &Window, name: &str) -> String {
    app.inputs.get(&window.key(name)).trim().to_lowercase()
}
