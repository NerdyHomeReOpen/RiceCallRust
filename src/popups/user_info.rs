//! The profile of a user: about, voice groups and, for the signed-in user, the form to change it.

use eframe::egui::{Shape, Stroke, vec2};

use super::{Popup, button, button_if, image_cropper};
use crate::{
    app::{App, Window, close},
    data::{Gender, Id, Server, User, time},
    dom::{El, Event, div, image, input, select, textarea},
    i18n::{self, t},
    theme,
    views::{
        self,
        emoji::{self, Tools},
        widgets::{self, level_icon, permission_icon, vip_icon},
    },
};

const ABOUT: i64 = 0;
const SERVERS: i64 = 1;
const EDIT: i64 = 2;

const FIRST_YEAR: i32 = 1900;

fn countries() -> Vec<String> {
    i18n::keys("country:")
}

/// Puts the profile into the fields of the form.
fn start_edit(app: &mut App, _: &Event) {
    let user = app.store.user.clone();
    // Without a country nothing is chosen, instead of the first one.
    let country = countries().iter().position(|country| *country == user.country).map_or(0, |place| place + 1);
    let window = app.win();
    let (name, signature, about) = (window.key("name"), window.key("signature"), window.key("about"));
    let (year, month, day) = user.birthday;
    window.set("tab", EDIT);
    window.set("gender", i64::from(user.gender == Gender::Female));
    window.set("country", country as i64);
    window.set("year", i64::from(year));
    window.set("month", i64::from(month));
    window.set("day", i64::from(day));
    app.inputs.set(name, user.name);
    app.inputs.set(signature, user.signature);
    app.inputs.set(about, user.about);
}

fn chosen_country(window: &Window) -> Option<String> {
    let place = (window.get("country") as usize).checked_sub(1)?;
    countries().into_iter().nth(place)
}

fn can_submit(app: &App, window: &Window) -> bool {
    !app.inputs.get(&window.key("name")).trim().is_empty() && window.is("country") && ["year", "month", "day"].iter().all(|part| window.is(part))
}

fn save(app: &mut App, _: &Event) {
    let window = app.win();
    let gender = if window.is("gender") { Gender::Female } else { Gender::Male };
    let birthday = (window.get("year") as i32, window.get("month") as u32, window.get("day") as u32);
    let Some(country) = chosen_country(window) else { return };
    window.set("tab", ABOUT);
    let keys = ["name", "signature", "about"].map(|name| window.key(name));
    let [name, signature, about] = keys.map(|key| app.inputs.get(&key).to_owned());
    app.inputs.set("signature", signature.clone());
    app.store.edit_user(User { name, signature, about, gender, birthday, country, ..app.store.user.clone() });
}

fn age(birthday: (i32, u32, u32)) -> i32 {
    let (year, month, day) = time::today();
    year - birthday.0 - i32::from((month, day) < (birthday.1, birthday.2))
}

pub fn view(app: &App, window: &Window, id: Id) -> El {
    let Some(user) = app.store.user_by_id(id) else { return div("popup-wrapper") };
    let is_self = id == app.store.user.id;
    let tab = window.get("tab");
    let silver = |button: El| button.class("button-silver");
    let edit_buttons = if tab == EDIT {
        vec![button_if(can_submit(app, window), "confirm", save).class("button-primary"), silver(button("cancel", |app, _| app.win().set("tab", ABOUT)))]
    } else {
        vec![silver(button("edit-profile", start_edit))]
    };
    let page = match tab {
        SERVERS => servers(app, window, user),
        EDIT => form(window),
        _ => about(app, window, user),
    };
    div("popup-wrapper")
        .child(head(app, user, is_self, tab))
        .when(is_self && tab != SERVERS, |el| el.child(div("profile-buttons").children(edit_buttons)))
        .child(page.key(("page", tab)))
        .child(
            div("profile-footer")
                .when(!app.store.is_friend(id) && !is_self, |el| el.child(button("apply-friend", move |app, _| app.open(Popup::ApplyFriend(id))).class("button-success")))
                .when(!is_self, |el| el.child(silver(button("chat", move |app, _| app.open(Popup::DirectMessage(id))))))
                .child(silver(button("close", close))),
        )
}

fn head(app: &App, user: &User, is_self: bool, tab: i64) -> El {
    let title_button = |classes: &'static str, act: fn(&mut App, &Event)| {
        div("w-[14px] h-[14px] cursor-pointer bg-no-repeat bg-position-[0_0] hover:bg-position-[-14px_0] active:bg-position-[-28px_0]").class(classes).click(act)
    };
    let tab_button = |index: i64, icon: &'static str, label: &str| {
        let is_selected = tab == index || tab == EDIT && index == ABOUT;
        div("profile-tab")
            .class_if(is_selected, "selected")
            // It waits while the profile is edited, but the name of the open page stays readable.
            .class(match (tab == EDIT, is_selected) {
                (true, true) => "pointer-events-none grayscale",
                (true, false) => "disabled",
                _ => "",
            })
            .child(div("shrink-0 bg-no-repeat").class(icon))
            .child(div("min-w-0 truncate").text(t(label)))
            .click(move |app, _| app.win().set("tab", index))
    };
    // The App copies the ID that the service uses, not the number that is shown.
    let id = Some(app.store.name_of(user.id)).filter(|id| !id.is_empty()).unwrap_or_else(|| user.display_id.clone());
    let avatar = div("profile-avatar -ml-px").child(image(user.avatar.clone(), "w-[71px] h-[71px]"));
    let choose = |app: &mut App, _: &Event| {
        image_cropper::choose(app, |app, avatar| {
            let user = User { avatar, ..app.store.user.clone() };
            app.store.edit_user(user);
        });
    };
    let name = div("flex shrink-0 gap-[3px] items-center max-w-full h-[27px] px-[20px] mt-[3px]")
        .child(div("min-w-0 truncate text-[19px] leading-[27px] cursor-text select-text").text(user.name.clone()))
        .when(user.vip > 0, |el| el.child(vip_icon(user.vip)))
        .child(level_icon(user, true))
        .when(user.is_verified, |el| el.child(div("shrink-0 w-[17px] h-[16px] bg-[url('/official.png')] bg-no-repeat bg-center bg-cover").title(t("is-official"))));
    let facts = format!("{} . {} . {}", t(user.gender.key()), age(user.birthday).max(0), t(&format!("country:{}", user.country)));
    let signature = div("max-w-full line-clamp-2 leading-[14px] text-center wrap-anywhere cursor-text select-text").text(user.signature.clone());
    div("relative flex shrink-0 flex-col items-center w-full h-[255px] pt-[24px] text-text-inverse bg-[url('/im/wallpaper.png')] bg-no-repeat bg-position-[-1px_-1px]")
        .window_drag()
        .child(
            div("absolute top-[6px] right-[7px] flex gap-[10px]")
                .child(title_button("bg-[url('/im/btn-min.png')]", views::minimize))
                .child(title_button("bg-[url('/im/btn-close.png')]", close)),
        )
        .child(if is_self { avatar.class("own cursor-pointer").click(choose) } else { avatar })
        .child(name)
        .child(div("shrink-0 leading-[18px] cursor-pointer select-text").text(format!("@{}", user.display_id)).click(move |_, event| event.ctx.copy_text(id)))
        .child(div("shrink-0 leading-[20px] pl-[10px]").text(facts))
        .child(div("flex shrink-0 items-center justify-center w-[420px] h-[28px]").child(if user.signature.is_empty() { signature } else { signature.title(user.signature.clone()) }))
        .child(
            div("absolute bottom-0 left-0 flex w-full")
                .child(tab_button(ABOUT, "w-[13px] h-[14px] bg-[url('/im/icon-about.png')]", "about-me"))
                .child(tab_button(SERVERS, "w-[18px] h-[14px] bg-[url('/im/icon-group.png')]", "servers"))
                .child(
                    div("profile-tab disabled")
                        .child(div("shrink-0 w-[16px] h-[14px] bg-[url('/im/icon_profile_song.png')] bg-no-repeat opacity-60"))
                        .child(div("min-w-0 truncate").text(t("songs"))),
                ),
        )
}

fn about(app: &App, window: &Window, user: &User) -> El {
    let quote = |classes: &'static str| div("shrink-0 w-[23px] h-[19px] bg-no-repeat").class(classes);
    let text = || {
        div("profile-section flex gap-[10px] px-px py-[17px] pb-[20px] mb-[3px] leading-[19px] text-text-color-quinary border-b border-profile-card-border")
            .child(quote("bg-[url('/card/bg_left_quote.png')]"))
            .child(div("flex-1 min-w-0 text-center whitespace-pre-wrap wrap-anywhere cursor-text select-text").text(user.about.clone()))
            .child(quote("self-end bg-[url('/card/bg_right_quote.png')]"))
    };
    let is_self = user.id == app.store.user.id;
    let recent = list(app.store.shared_servers(user.id).recent, "not-public-recent-servers", "no-recent-servers", |server| {
        div("")
            .when(is_self && server.is_owned, |el| el.child(div("shrink-0 w-[13px] h-[15px] mr-[5px] bg-[url('/icon_creator.png')] bg-contain")))
            .child(div("shrink-0 w-[12px] h-[12px] mr-[3px] bg-[url('/card/icon_id.jpg')]"))
            .child(div("").text(server.display_id.clone()))
    });
    div("profile-page")
        .when(!user.about.is_empty(), |el| el.child(text()))
        .child(div("profile-section profile-title").text(t("recent-servers")))
        .child(recent)
        .child(div("profile-section profile-title").text(t("recent-earned")))
        .child(badges(window, user))
}

/// The badges, as many as there is room for, and arrows to the others.
fn badges(window: &Window, user: &User) -> El {
    const PER_PAGE: usize = 13;
    let last = user.badges.len().saturating_sub(1) / PER_PAGE;
    let page = (window.get("badges") as usize).min(last);
    let shown = (page * PER_PAGE..user.badges.len().min((page + 1) * PER_PAGE))
        .map(|index| div("flex shrink-0 items-center justify-center w-[28px] h-[26px] bg-no-repeat bg-center hover:bg-[url('/card/bg_medal_icon.png')]").child(widgets::badge(user, index)));
    let arrow = |to: Option<usize>, corners: [(f32, f32); 3]| {
        let color = theme::color(if to.is_some() { "profile-arrow" } else { "profile-arrow-disabled" });
        let arrow = div("flex items-center justify-center w-[14px] h-[26px]").child(div("w-[10px] h-[10px]").paint(move |painter, rect| {
            let corners = corners.map(|(x, y)| rect.min + vec2(x, y));
            painter.add(Shape::convex_polygon(corners.to_vec(), color, Stroke::NONE));
        }));
        match to {
            Some(page) => arrow.class("cursor-pointer").click(move |app, _| app.win().set("badges", page as i64)),
            None => arrow,
        }
    };
    let arrows = || {
        div("flex mr-[4px] ml-auto")
            .child(arrow(page.checked_sub(1), [(10.0, 0.0), (10.0, 10.0), (0.0, 5.0)]))
            .child(arrow((page < last).then_some(page + 1), [(0.0, 0.0), (10.0, 5.0), (0.0, 10.0)]))
    };
    div("profile-section flex items-center h-[34px] pl-[5px] bg-profile-card border border-profile-card-border").children(shown).when(last > 0, |el| el.child(arrows()))
}

fn servers(app: &App, window: &Window, user: &User) -> El {
    let is_favorites = window.is("favorites");
    let lists = app.store.shared_servers(user.id);
    let gender = user.gender;
    let role = |server: &Server| {
        div("")
            .child(permission_icon(gender, server.permission))
            .child(div("shrink-0 w-[12px] h-[12px] mr-[2px] ml-auto bg-[url('/card/icon_contribu.png')] bg-no-repeat"))
            .child(div("").text(server.contribution.to_string()))
    };
    let choice = select("plain", vec![t("joined-servers"), t("favorited-servers")], usize::from(is_favorites), |app, index| app.win().set("favorites", index as i64));
    div("profile-page").child(div("profile-section flex mt-[8px] mb-[13px]").child(choice)).child(if is_favorites {
        list(lists.favorite, "not-public-favorite-servers", "no-favorite-servers", role)
    } else {
        list(lists.joined, "not-public-joined-servers", "no-joined-servers", role)
    })
}

/// A card of a voice group with `details` below its name.
fn card(server: &Server, details: El) -> El {
    let id = server.id;
    div("profile-card")
        .child(image(server.avatar.clone(), "shrink-0 w-[36px] h-[36px]"))
        .child(
            div("flex flex-1 flex-col self-start gap-[4px] min-w-0 -mt-[2px] leading-[16px]")
                .child(div("truncate").text(server.name.clone()))
                .child(details.class("flex items-center h-[16px] text-text-color-quinary")),
        )
        .double_click(move |app, _| app.join_server(id))
}

/// Cards of voice groups, or a line that says why there are none.
fn list(servers: Option<Vec<Server>>, hidden_key: &str, empty_key: &str, details: impl Fn(&Server) -> El) -> El {
    let tip = |lines: Vec<String>| div("profile-section").child(div("profile-tip").children(lines.into_iter().map(|line| div("").text(line))));
    match servers {
        None => tip(vec![t(&format!("{hidden_key}.top")), t(&format!("{hidden_key}.bottom"))]),
        Some(servers) if servers.is_empty() => tip(vec![t(empty_key)]),
        Some(servers) => div("profile-section grid grid-cols-2 gap-x-[5px] gap-y-[7px]").children(servers.iter().map(|server| card(server, details(server)))),
    }
}

fn form(window: &Window) -> El {
    let field = |label: &str, content: El| div("profile-field").child(div("leading-[20px]").text(t(label))).child(content);
    let (this_year, this_month, this_day) = time::today();
    let (year, month, day) = (window.get("year") as i32, window.get("month") as u32, window.get("day") as u32);
    let two_digits = |last: u32| (1..=last).map(|number| format!("{number:02}")).collect();
    // Days that are still to come cannot be chosen.
    let months = if year == this_year { this_month } else { 12 };
    let days = if (year, month) == (this_year, this_month) { this_day } else { time::days_in(year, month) };
    let birthday = div("flex gap-[3px]")
        .child(select("w-0! flex-[78]", (FIRST_YEAR..=this_year).rev().map(|year| year.to_string()).collect(), (this_year - year) as usize, move |app, index| {
            set_birthday(app, this_year - index as i32, month, day);
        }))
        .child(select("w-0! flex-[53]", two_digits(months), month as usize - 1, move |app, index| set_birthday(app, year, index as u32 + 1, day)))
        .child(select("w-0! flex-[51]", two_digits(days), day as usize - 1, move |app, index| set_birthday(app, year, month, index as u32 + 1)));
    let mut countries: Vec<String> = countries().iter().map(|key| t(&format!("country:{key}"))).collect();
    let has_country = window.is("country");
    if !has_country {
        countries.insert(0, String::new());
    }
    let country = window.get("country") as usize;
    let signature = div("relative flex items-center")
        .child(input(window.key("signature"), "field h-[30px]! pr-[28px]!").max_len(100))
        .child(div("absolute right-[5px]").child(emoji::button(false, Tools::None, window.key("signature"))));
    let about = textarea(window.key("about"), "text-box h-[51px] leading-[16px] bg-card-background border-profile-line").max_len(200);
    div("flex-1 min-h-0 px-[19px] pt-[5px] pb-[10px] overflow-x-hidden overflow-y-auto bg-card-background").child(
        div("grid grid-cols-[190px_190px] gap-x-[20px] gap-y-[18px] leading-[20px] text-text-color-secondary")
            .child(field("nickname", input(window.key("name"), "field").max_len(32)))
            .child(field("gender", select("", vec![t("male"), t("female")], window.get("gender") as usize, |app, index| app.win().set("gender", index as i64))))
            .child(field("country", select("", countries, country.saturating_sub(1), move |app, index| app.win().set("country", index as i64 + i64::from(has_country)))))
            .child(field("birthdate", birthday))
            .child(field("signature", signature).class("col-span-2"))
            .child(field("about-me", about).class("col-span-2")),
    )
}

fn set_birthday(app: &mut App, year: i32, month: u32, day: u32) {
    let (this_year, this_month, this_day) = time::today();
    let month = if year == this_year { month.min(this_month) } else { month };
    let last = if (year, month) == (this_year, this_month) { this_day } else { time::days_in(year, month) };
    let window = app.win();
    window.set("year", i64::from(year));
    window.set("month", i64::from(month));
    window.set("day", i64::from(day.min(last)));
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, Pos2, Rect};

    use super::*;

    #[test]
    fn a_profile_without_a_country_is_not_saved_with_the_first_one() {
        let event = Event { ctx: Context::default(), pos: Pos2::ZERO, rect: Rect::ZERO, before: Rect::ZERO, is_hover: false };
        let mut app = App::new(&event.ctx);
        for (country, chosen) in [("", None), ("japan", Some("japan"))] {
            app.store.user.country = country.into();
            app.open(Popup::UserInfo(app.store.user.id));
            app.current_for_test();
            start_edit(&mut app, &event);
            assert_eq!(chosen_country(app.window()).as_deref(), chosen);
            assert_eq!(can_submit(&app, app.window()), chosen.is_some());
        }
    }
}
