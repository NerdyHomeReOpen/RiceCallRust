//! Small pieces that several screens share.

use super::menu::{CardKind, show_card};
use crate::{
    app::App,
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

/// `usergrade.png` has 5 columns of 15 px cells; levels above 56 use the last one.
pub fn level_icon(user: &User, has_title: bool) -> El {
    let cell = user.level.clamp(1, 56) - 1;
    let title = format!("{}: {}, {}: {}, {}: {}", t("level"), user.level, t("xp"), user.xp, t("required-xp"), user.required_xp.saturating_sub(user.xp));
    div("w-[15px] min-w-[15px] h-[15px] min-h-[15px] bg-[url('/usergrade.png')] bg-no-repeat")
        .bg_pos(-15.0 * (cell % 5) as f32, -15.0 * (cell / 5) as f32)
        .when(has_title, |el| el.title(title))
}

pub fn badge_list(user: &User, max: usize) -> El {
    badges(user, max, "flex gap-[2px]")
}

pub fn badge_grid(user: &User, max: usize) -> El {
    badges(user, max, "grid grid-cols-[repeat(auto-fill,minmax(17px,1fr))] auto-rows-[17px] w-full")
}

fn badges(user: &User, max: usize, classes: &'static str) -> El {
    div(classes).children(shown_badges(user, crate::data::time::now()).take(max).map(|index| badge(user, index)))
}

/// Places of the badges whose time is not over.
fn shown_badges(user: &User, now: i64) -> impl Iterator<Item = usize> {
    user.badges.iter().enumerate().filter(move |(_, badge)| badge.shown_until.is_none_or(|until| until >= now)).map(|(index, _)| index)
}

/// One badge; resting on it shows what it is.
pub fn badge(user: &User, index: usize) -> El {
    image(user.badges[index].icon.clone(), "w-[16px] h-[16px] shrink-0").hover(show_card(CardKind::Badge(user.id, index)))
}

/// `input[type=checkbox]` of the App.
pub fn checkbox(is_checked: bool, act: impl FnOnce(&mut App, &Event) + 'static) -> El {
    div("check").class_if(is_checked, "checked").click(act)
}

/// `input[type=radio]` of the App.
pub fn radio(is_checked: bool, act: impl FnOnce(&mut App, &Event) + 'static) -> El {
    div("radio").class_if(is_checked, "checked").click(act)
}

/// The value from 0 to 1 at a place on a slider of this length, whose thumb stays inside.
fn slider_share(place: f32, length: f32, thumb: f32) -> f32 {
    ((place - thumb / 2.0) / (length - thumb)).clamp(0.0, 1.0)
}

/// `.slider-vertical` of the App: a volume from 0 to 1.
pub fn volume_slider(value: f32, set: impl FnOnce(&mut App, f32) + 'static) -> El {
    const HEIGHT: f32 = 102.0;
    const THUMB: f32 = 16.0;
    let room = HEIGHT - THUMB;
    div("relative w-[16px] cursor-pointer")
        .h(HEIGHT)
        .child(div("absolute inset-y-0 left-[2px] w-[12px] frame-[ctrl/cells/slider-vertical-track.png,5_fill]"))
        // It ends at the middle of the thumb.
        .child(div("absolute bottom-0 left-[2px] w-[12px] frame-[ctrl/cells/slider-vertical-bar.png,5_fill]").h(THUMB / 2.0 + room * value))
        .child(div("absolute left-0 w-[16px] h-[16px] bg-[url('/ctrl/SliderBar_drager.png')] hover:bg-position-[-16px_0] active:bg-position-[-32px_0]").top(room * (1.0 - value)))
        .drag(|app, event| set(app, slider_share(event.rect.bottom() - event.pos.y, event.rect.height(), THUMB)))
}

/// `.threshold-bar` of the App: from which loudness on the microphone sends, and how loud it is while it does. Both go from 0 to 1.
pub fn threshold_bar(threshold: f32, loudness: f32, set: impl FnOnce(&mut App, f32) + 'static) -> El {
    const WIDTH: f32 = 120.0;
    const THUMB: f32 = 8.0;
    let room = WIDTH - THUMB;
    let is_active = loudness > threshold;
    let sound = div("relative w-[120px] h-[6px] px-[7px] frame-[channel/threshold_icon.png,0_7]")
        .child(div("w-[106px] h-[6px] bg-[url('/channel/threshold_frontgrd.png')] bg-size-[100%_100%]"));
    div("flex gap-[3px] items-end")
        .child(
            div("relative shrink-0 h-[20px] cursor-pointer bg-[url('/channel/ThresholdBg.png')]")
                .w(WIDTH)
                .when(is_active, |el| el.child(div("absolute left-0 bottom-[3px] h-[6px] overflow-hidden").w(THUMB + room * loudness).child(sound)))
                // No line over the round end.
                .child(div("absolute left-0 bottom-[3px] w-[105px] h-[6px] bg-[url('/channel/ThresholdLine.png')]"))
                .child(div("absolute top-0 w-[8px] h-[20px] bg-[url('/channel/Thresholdslider.png')]").left(room * threshold))
                .drag(|app, event| set(app, slider_share(event.pos.x - event.rect.left(), event.rect.width(), THUMB))),
        )
        .child(div("shrink-0 w-[12px] h-[12px] bg-[url('/channel/ThresholdSpeaking.png')]").class_if(!is_active, "bg-position-[-12px_0]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_are_shown_until_their_time_is_over() {
        let badge = |shown_until| crate::data::Badge { name: String::new(), description: String::new(), icon: String::new(), nickname: String::new(), shown_until };
        let user = User { badges: vec![badge(None), badge(Some(9)), badge(Some(10))], ..Default::default() };
        assert_eq!(shown_badges(&user, 10).collect::<Vec<_>>(), [0, 2]);
    }

    #[test]
    fn the_middle_of_the_thumb_follows_the_pointer() {
        assert_eq!([-5.0, 8.0, 51.0, 94.0, 200.0].map(|place| slider_share(place, 102.0, 16.0)), [0.0, 0.0, 0.5, 1.0, 1.0]);
    }
}
