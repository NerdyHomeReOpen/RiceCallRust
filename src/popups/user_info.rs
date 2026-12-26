//! The profile of a user: about, voice groups and, for the signed-in user, the form to change it.

use super::{Popup, button, button_if, forms::FIELD, image_cropper};
use crate::{
    app::{App, Window, close},
    data::{Gender, Id, Server, User, time},
    dom::{El, Event, div, image, input, select, textarea},
    i18n::{self, t},
    views::{
        self, emoji,
        widgets::{level_icon, permission_icon, vip_icon},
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
    let country = countries().iter().position(|country| *country == user.country).unwrap_or(0);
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

fn save(app: &mut App, _: &Event) {
    let window = app.win();
    window.set("tab", ABOUT);
    let gender = if window.is("gender") { Gender::Female } else { Gender::Male };
    let birthday = (window.get("year") as i32, window.get("month") as u32, window.get("day") as u32);
    let country = countries().swap_remove(window.get("country") as usize);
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
    let is_friend = app.store.is_friend(id);
    let tab = window.get("tab");
    let can_submit = !app.inputs.get(&window.key("name")).trim().is_empty();
    div("popup-wrapper flex flex-col justify-between h-full min-h-0")
        .child(head(user, is_self, tab))
        .when(is_self && tab != SERVERS, |el| {
            el.child(
                div("z-1 flex shrink-0 gap-[10px] items-center justify-end min-h-[45px] p-[10px] gradient-bar border-b border-border")
                    .children(if tab == EDIT {
                        vec![
                            button_if(can_submit, "confirm", save).class("button-primary"),
                            button("cancel", |app, _| app.win().set("tab", ABOUT)),
                        ]
                    } else {
                        vec![button("edit-profile", start_edit)]
                    }),
            )
        })
        .child(div("flex flex-1 flex-col justify-start w-full min-h-0 p-[10px] overflow-y-auto").key(tab).children(match tab {
            SERVERS => servers(app, window, user),
            EDIT => vec![form(window)],
            _ => about(app, user),
        }))
        .child(
            div("popup-footer")
                .when(!is_friend && !is_self, |el| el.child(button("add-friend", move |app, _| app.open(Popup::ApplyFriend(id))).class("button-success")))
                .child(if is_self { button("close", close) } else { button("chat", move |app, _| app.open(Popup::DirectMessage(id))) }),
        )
}

fn head(user: &User, is_self: bool, tab: i64) -> El {
    let title_button = |classes: &'static str, act: fn(&mut App, &Event)| {
        div("w-[14px] h-[14px] cursor-pointer bg-no-repeat bg-position-[0_0] bg-cover hover:bg-position-[-14px_0] active:bg-position-[-28px_0]").class(classes).click(act)
    };
    let tab_button = |index: i64, icon: &'static str, label: &str| {
        let is_selected = tab == index || tab == EDIT && index == ABOUT;
        div("flex gap-[5px] items-center justify-center w-1/2 h-[38px] pb-[6px] cursor-pointer bg-[url('/im/userpage_tab.svg')] bg-repeat bg-auto")
            .class(if is_selected { "bg-position-[0_-38px]" } else { "bg-position-[0_0]" })
            .class_if(tab == EDIT, "disabled")
            .child(div("bg-no-repeat bg-position-[0_0] bg-contain").class(icon))
            .text(t(label))
            .click(move |app, _| app.win().set("tab", index))
    };
    let id = user.display_id.clone();
    div("relative flex flex-col shrink-0 gap-[5px] items-center justify-center w-full min-h-[225px] pt-[30px] pb-[60px] text-text-inverse bg-[url('/im/wallpaper.svg')] bg-cover")
        .window_drag()
        .child(
            div("absolute top-[10px] right-0 flex items-center justify-evenly w-[50px]")
                .child(title_button("bg-[url('/im/btn-min.svg')]", views::minimize))
                .child(title_button("bg-[url('/im/btn-close.svg')]", close)),
        )
        .child(
            div("relative w-[74px] h-[74px]")
                .class_if(is_self, "cursor-pointer hover:rounded-[3px] hover:shadow-white")
                .child(image(user.avatar.clone(), "w-[74px] h-[74px]"))
                .child(div("absolute -top-[7px] -left-[7px] z-1 w-[88px] h-[88px] bg-[url('/im/avatar_border.svg')] bg-no-repeat bg-position-[0_0]"))
                .when(is_self, |el| el.click(|app, _| {
                    image_cropper::choose(app, |app, avatar| {
                        let user = crate::data::User { avatar, ..app.store.user.clone() };
                        app.store.edit_user(user);
                    });
                })),
        )
        .child(
            div("row gap-[3px] mt-[5px] w-auto!")
                .child(div("max-w-[250px] truncate text-[20px] font-bold text-text-inverse").text(user.name.clone()))
                .when(user.vip > 0, |el| el.child(vip_icon(user.vip)))
                .child(level_icon(user, true))
                .when(user.is_verified, |el| el.child(div("w-[17px] h-[16px] bg-[url('/official.svg')] bg-no-repeat bg-center bg-cover").title(t("is-official")))),
        )
        .child(div("text-text-inverse cursor-pointer").text(format!("@{}", user.display_id)).click(move |_, event| event.ctx.copy_text(id)))
        .child(div("text-text-inverse").text(format!("{} · {} · {}", t(user.gender.key()), age(user.birthday), t(&format!("country:{}", user.country)))))
        .child(div("max-w-[75%] text-text-inverse text-center").text(user.signature.clone()))
        .child(
            div("absolute left-0 bottom-0 flex w-full")
                .child(tab_button(ABOUT, "min-w-[13px] min-h-[14px] bg-[url('/im/icon-about.svg')]", "about-me"))
                .child(tab_button(SERVERS, "min-w-[18px] min-h-[14px] bg-[url('/im/icon-group.svg')]", "servers")),
        )
}

fn about(app: &App, user: &User) -> Vec<El> {
    let quote = |classes: &'static str| div("min-w-[23px] min-h-[19px] bg-no-repeat bg-cover").class(classes);
    let mut parts = Vec::new();
    if !user.about.is_empty() {
        parts.push(
            div("flex flex-1 items-center justify-between py-[10px] px-[15px] mb-[10px] text-text-color-quaternary border-b border-border")
                .child(quote("self-start mr-[10px] bg-[url('/card/bg_left_quote.svg')]"))
                .child(div("flex flex-wrap items-center justify-start break-all").text(user.about.replace('\n', " ")))
                .child(quote("self-end ml-[10px] bg-[url('/card/bg_right_quote.svg')]")),
        );
    }
    let is_self = user.id == app.store.user.id;
    let recent = app.store.shared_servers(user.id).recent;
    parts.push(div("label").text(t("recent-servers")));
    parts.push(list(recent, "not-public-recent-servers", "no-recent-servers", |server| {
        let line = div("flex flex-row items-center")
            .when(is_self && server.is_owned, |el| el.child(div("w-[13px] h-[15px] mr-[5px] bg-[url('/icon_creator.svg')] bg-position-[0_0] bg-contain")))
            .child(
                div("flex items-center text-text-color-quaternary")
                    .child(div("w-[12px] h-[12px] mr-[2px] bg-[url('/card/icon_id.svg')] bg-no-repeat bg-position-[0_0] bg-contain"))
                    .text(server.display_id.clone()),
            );
        card(server, line)
    }));
    parts.push(div("label").text(t("recent-earned")));
    parts.push(div("flex gap-[2px] items-center min-h-[30px] p-[2px] bg-background-secondary border border-border").children((0..user.badges.len()).map(|index| {
        div("flex p-[2px] border border-transparent hover:bg-hover hover:border-border hover:rounded-[2px]").child(views::widgets::badge(user, index))
    })));
    parts
}

fn servers(app: &App, window: &Window, user: &User) -> Vec<El> {
    let is_favorites = window.is("favorites");
    let lists = app.store.shared_servers(user.id);
    let gender = user.gender;
    let member_line = |server: &Server| {
        div("flex flex-row items-center justify-between").child(permission_icon(gender, server.permission)).child(
            div("flex items-center min-w-[30px] text-text-color-quaternary")
                .child(div("min-w-[12px] min-h-[12px] mr-[2px] bg-[url('/card/icon_contribu.svg')] bg-no-repeat bg-position-[0_0] bg-auto"))
                .text(server.contribution.to_string()),
        )
    };
    let content = if is_favorites {
        list(lists.favorite, "not-public-favorite-servers", "no-favorite-servers", |server| card(server, member_line(server)))
    } else {
        list(lists.joined, "not-public-joined-servers", "no-joined-servers", |server| card(server, member_line(server)))
    };
    vec![
        select("", vec![t("joined-servers"), t("favorited-servers")], usize::from(is_favorites), |app, index| app.win().set("favorites", index as i64)),
        content,
    ]
}

/// Cards of voice groups, or a line that says why there are none.
fn list(servers: Option<Vec<Server>>, hidden_key: &str, empty_key: &str, card: impl Fn(&Server) -> El) -> El {
    let tip = |lines: Vec<String>| {
        div("flex flex-col items-center justify-center w-full h-[76px] text-[16px] leading-[1.2] text-text-server-tips text-center bg-[url('/card/bg_list_tips.svg')] bg-no-repeat bg-center bg-auto")
            .children(lines.into_iter().map(|line| div("").text(line)))
    };
    div("flex flex-row flex-wrap shrink-0 gap-[5px] items-center justify-start py-[5px] px-0").children(match servers {
        None => vec![tip(vec![t(&format!("{hidden_key}.top")), t(&format!("{hidden_key}.bottom"))])],
        Some(servers) if servers.is_empty() => vec![tip(vec![t(empty_key)])],
        Some(servers) => servers.iter().map(card).collect(),
    })
}

fn card(server: &Server, line: El) -> El {
    let id = server.id;
    // Two cards in a row of 420 px.
    div("flex flex-row gap-[5px] items-center p-[5px] cursor-pointer bg-background-secondary border border-border")
        .w(207.5)
        .child(image(server.avatar.clone(), "w-[35px] h-[35px]"))
        .child(
            div("flex flex-1 flex-col justify-between min-h-[33px] overflow-hidden")
                .child(div("truncate text-text-color-quaternary").text(server.name.clone()))
                .child(line),
        )
        .double_click(move |app, _| app.join_server(id))
}

fn form(window: &Window) -> El {
    let field = |label: &str, content: El| div("input-box col").child(div("label").text(t(label))).child(content);
    let (this_year, this_month, this_day) = time::today();
    let (year, month, day) = (window.get("year") as i32, window.get("month") as u32, window.get("day") as u32);
    let two_digits = |last: u32| (1..=last).map(|number| format!("{number:02}")).collect();
    // Days that are still to come cannot be chosen.
    let months = if year == this_year { this_month } else { 12 };
    let days = if (year, month) == (this_year, this_month) { this_day } else { time::days_in(year, month) };
    div("col")
        .child(
            div("row")
                .child(field("nickname", input(window.key("name"), FIELD).max_len(32)))
                .child(field("gender", select("w-full", vec![t("male"), t("female")], window.get("gender") as usize, |app, index| app.win().set("gender", index as i64)))),
        )
        .child(
            div("row")
                .child(field(
                    "country",
                    select("w-full", countries().iter().map(|key| t(&format!("country:{key}"))).collect(), window.get("country") as usize, |app, index| {
                        app.win().set("country", index as i64);
                    }),
                ))
                .child(field(
                    "birthdate",
                    div("row")
                        .child(select("w-full shrink", (FIRST_YEAR..=this_year).rev().map(|year| year.to_string()).collect(), (this_year - year) as usize, move |app, index| {
                            set_birthday(app, this_year - index as i32, month, day);
                        }))
                        .child(select("w-full shrink", two_digits(months), month as usize - 1, move |app, index| set_birthday(app, year, index as u32 + 1, day)))
                        .child(select("w-full shrink", two_digits(days), day as usize - 1, move |app, index| set_birthday(app, year, month, index as u32 + 1))),
                )),
        )
        .child(field(
            "signature",
            div("relative flex items-center w-full")
                .child(input(window.key("signature"), FIELD).class("pr-[28px]").max_len(100))
                .child(div("absolute right-[5px]").child(emoji::button(false, || {
                    emoji::Picker::new(false, |app, code| {
                        let key = app.win().key("signature");
                        app.inputs.insert(&key, code);
                    })
                }))),
        ))
        .child(field("about-me", textarea(window.key("about"), super::forms::AREA).class("h-[80px]").max_len(200)))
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
