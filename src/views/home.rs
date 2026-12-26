//! Home page: announcements, recommended and own voice groups, search.

use super::{
    markdown,
    menu::{Items, Menu, item},
};
use crate::{
    app::{App, Window},
    data::{Announcement, Server, permission, time},
    dom::{El, Event, div, image, input},
    i18n::{t, tf},
    popups::Popup,
};

const SLIDE_SECONDS: f64 = 8.0;
const PAGE: &str = "relative flex flex-col gap-[10px] items-center justify-start w-full h-full max-h-full p-[25px] overflow-y-scroll bg-background-secondary";
const NAV: &str = "relative flex flex-row items-center justify-center min-w-max h-[30px] p-[5px] mr-[15px] text-text-color-quaternary cursor-pointer border border-transparent rounded-[5px] hover:bg-hover hover:border-border";
const SLIDE: &str = "relative flex flex-col items-center justify-center shrink-0 w-full h-full rounded-[5px] text-[36px] font-black text-text-color-tertiary text-center bg-banner-background";

pub fn view(app: &App, window: &Window) -> El {
    let is_personal = window.is("home-personal");
    let page = if is_personal {
        div(PAGE).key("personal").child(
            div("w-full max-w-[900px]")
                .child(server_list(app, window, "recent-servers", app.store.servers.iter().filter(|s| s.is_recent)))
                .child(server_list(app, window, "my-servers", app.store.servers.iter().filter(|s| s.permission > permission::GUEST)))
                .child(server_list(app, window, "favorited-servers", app.store.servers.iter().filter(|s| s.is_favorite))),
        )
    } else {
        div(PAGE)
            .key("home")
            .child(div("w-full max-w-[900px]").child(banner(app, window)))
            .child(div("w-full max-w-[900px]").child(server_list(app, window, "recommend-server", app.store.servers.iter().filter(|s| s.is_recommended && !s.is_official))))
            .child(div("w-full max-w-[900px]").child(server_list(app, window, "official-server", app.store.servers.iter().filter(|s| s.is_official))))
    };
    div("relative flex flex-1 flex-col w-full min-w-0 min-h-0")
        .child(div("flex items-center justify-between shrink-0 px-[8px] py-[4px] bg-background border-b border-b-border").child(left_buttons(app, window)).child(middle_button(is_personal)).child(right_buttons(is_personal)))
        .child(div("flex flex-1 min-h-0").child(page))
        .when(window.is("announcement"), |el| match app.store.announcements.get(window.get("announcement") as usize - 1) {
            Some(announcement) => el.child(announcement_view(announcement)),
            None => el,
        })
}

fn left_buttons(app: &App, window: &Window) -> El {
    div("flex items-center w-auto")
        .child(div("min-w-[15px] min-h-[15px] mr-[15px] cursor-pointer bg-position-[0_0] hover:bg-position-[-16px_0] bg-[url('/icon_left_arrow.svg')]"))
        .child(div("min-w-[15px] min-h-[15px] mr-[15px] cursor-pointer bg-position-[0_0] hover:bg-position-[-16px_0] bg-[url('/icon_right_arrow.svg')]"))
        .child(search_bar(app, window))
}

fn middle_button(is_personal: bool) -> El {
    div("flex items-center w-auto").child(
        div(NAV)
            .child(div("mr-[5px] min-w-[20px] min-h-[20px] bg-[url('/icon_home_page.svg')]"))
            .text(t("home"))
            .when(!is_personal, |el| el.child(div("absolute bottom-[-5px] left-0 w-full h-[2px] bg-main-color")))
            .click(|app, _| app.win().set("home-personal", 0)),
    )
}

fn right_buttons(is_personal: bool) -> El {
    let section = if is_personal {
        div(NAV).child(div("mr-[5px] min-w-[12px] min-h-[12px] bg-[url('/back.svg')]")).text(t("back"))
    } else {
        div(NAV).child(div("mr-[5px] min-w-[12px] min-h-[12px] bg-[url('/icon_person.svg')]")).text(t("personal-exclusive"))
    };
    div("flex items-center w-auto")
        .child(
            div(NAV)
                .child(div("mr-[5px] min-w-[12px] min-h-[12px] bg-[url('/icon_create.svg')]"))
                .text(t("create-server"))
                .click(|app, _| app.open(Popup::CreateServer)),
        )
        .child(section.key("section").click(|app, _| app.win().toggle("home-personal")))
}

fn search_bar(app: &App, window: &Window) -> El {
    let text = app.inputs.get("home/search").trim().to_lowercase();
    let is_match = |server: &&Server| server.name.to_lowercase().contains(&text) || server.display_id.contains(&text);
    let found: Vec<&Server> = if text.is_empty() || window.is("search-hidden") { Vec::new() } else { app.store.servers.iter().filter(is_match).collect() };
    let exact = found.iter().find(|server| server.display_id == text);
    let is_own = |server: &Server| server.is_recent || server.is_favorite || server.permission > permission::GUEST;
    let rest = |own: bool| -> Vec<&Server> { found.iter().copied().filter(|s| s.display_id != text && is_own(s) == own).collect() };
    let group = |label: String, servers: Vec<&Server>| {
        div("flex flex-col").when(!servers.is_empty(), |el| el.child(div("w-full p-[10px] truncate").text(label)).children(servers.into_iter().map(search_result)))
    };
    div("relative flex items-center min-w-[180px] mr-[15px] bg-background")
        .child(
            input("home/search", "flex-1 px-[10px] py-[5px] h-[27px] text-text-color-quinary border border-border rounded-[5px]")
                .placeholder(t("search-server-placeholder"))
                .change(|app, _| {
                    app.win().set("search-hidden", 0);
                    app.search_servers();
                })
                .enter(|app, _| {
                    let text = app.inputs.get("home/search").trim().to_owned();
                    if !app.enter_number(&text) && app.store.is_live() {
                        app.search_servers_now(true);
                    }
                }),
        )
        .when(!text.is_empty(), |el| {
            el.child(
                div("absolute right-[5px] w-[13px] h-[13px] cursor-pointer bg-background bg-[url('/channel/searchCancel.svg')] bg-position-[0_0] hover:bg-position-[-13px_0] active:bg-position-[-26px_0]")
                    .click(|app, _| app.inputs.set("home/search", "")),
            )
            // The App draws the magnifier over the cross, too.
            .child(div("absolute right-[5px] w-[16px] h-[16px] bg-background bg-[url('/icon_search.svg')] bg-no-repeat pointer-events-none"))
        })
        .when(!found.is_empty(), |el| {
            el.child(
                div("absolute top-full left-0 z-10000 flex flex-col w-[220px] max-h-[400px] mt-[4px] overflow-y-auto bg-background rounded-[3px] shadow-box-shadow [&::-webkit-scrollbar]:hidden")
                    .when(exact.is_some(), |el| {
                        el.child(div("w-full p-[10px] truncate bg-hover").text(tf("quick-enter-server", &[&text]))).children(exact.map(|server| search_result(server)))
                    })
                    .child(group(t("personal-exclusive"), rest(true)))
                    .child(group(t("related-search"), rest(false))),
            )
        })
        .outside(|app, _| app.win().set("search-hidden", 1))
}

fn search_result(server: &Server) -> El {
    let id = server.id;
    div("flex shrink-0 items-center h-[50px] px-[10px] py-[5px] cursor-pointer hover:bg-hover")
        .child(image(server.avatar.clone(), "w-[40px] h-[40px]"))
        .child(
            div("flex flex-1 flex-col justify-around h-full ml-[10px] truncate").child(div("text-text-color-quaternary truncate").text(server.name.clone())).child(
                div("flex items-center text-text-color-quaternary")
                    .child(div("min-w-[12px] min-h-[12px] mr-[5px] bg-[url('/channel/ID.svg')] bg-no-repeat"))
                    .child(div("truncate").text(server.display_id.clone())),
            ),
        )
        .click(move |app, _| {
            app.inputs.set("home/search", "");
            app.join_server(id);
        })
}

/// Which slide shows now. It moves on by itself; choosing one starts the time again.
fn slide(app: &App, window: &Window) -> usize {
    let count = app.store.announcements.len().max(1);
    let since = app.now - window.get("slide-since") as f64 / 1000.0;
    (window.get("slide") as usize + (since.max(0.0) / SLIDE_SECONDS) as usize) % count
}

fn show_slide(app: &mut App, index: usize) {
    let now = (app.now * 1000.0) as i64;
    let window = app.win();
    window.set("slide", index as i64);
    window.set("slide-since", now);
}

fn banner(app: &App, window: &Window) -> El {
    let count = app.store.announcements.len();
    let current = slide(app, window);
    // `p-[25px]` on both sides and the scrollbar; the banner is a third as high as wide.
    let width = (app.main_size.x - 58.0).min(900.0);
    let arrow = "absolute top-1/2 z-10 flex items-center justify-center w-[30px] h-[30px] text-[10px] text-text-inverse cursor-pointer bg-overlay-control rounded-[10px] hover:bg-overlay-control-hover hidden group-hover:flex";
    let empty = || div(SLIDE).child(image("ricecall_logo.svg", "h-[80px]"));
    let slides: Vec<El> = if count == 0 {
        vec![empty()]
    } else {
        let show = |(index, announcement): (usize, &Announcement)| {
            let slide = if announcement.image.is_empty() { empty().text(announcement.title.clone()) } else { div(SLIDE).child(poster(&announcement.image)) };
            slide.click(move |app, _| app.win().set("announcement", index as i64 + 1))
        };
        app.store.announcements.iter().enumerate().map(show).collect()
    };
    div("group relative flex overflow-hidden rounded-[5px]")
        .h(width / 3.0)
        .child(div("flex flex-row w-full h-full overflow-x-auto [&::-webkit-scrollbar]:hidden").scroll_x(current as f32 * width).children(slides))
        .when(count > 0, |el| {
            el.child(div("absolute bottom-[5px] left-0 right-0 flex gap-[8px] justify-center py-[5px]").children((0..count).map(|index| {
                div("h-[8px] rounded-[4px] cursor-pointer")
                    .class(if index == current { "w-[16px] bg-text-inverse shadow-soft" } else { "w-[8px] bg-overlay-control hover:bg-overlay-control-hover" })
                    .click(move |app, _| show_slide(app, index))
            })))
            .child(div(arrow).class("left-[10px]").text("◀").click(move |app, _| show_slide(app, (current + count - 1) % count)))
            .child(div(arrow).class("right-[10px]").text("▶").click(move |app, _| show_slide(app, (current + 1) % count)))
        })
}

fn server_list<'a>(app: &App, window: &Window, title: &'static str, servers: impl Iterator<Item = &'a Server>) -> El {
    let servers: Vec<&Server> = servers.collect();
    let is_expanded = window.is(title);
    let shown = if is_expanded { servers.len() } else { servers.len().min(6) };
    let width = if app.main_size.x <= 900.0 { 550.0 } else { 830.0 };
    div("flex flex-col")
        .child(div("p-[10px] my-[10px] text-[20px] font-bold border-b-2 border-b-border").text(t(title)))
        .child(
            div("flex flex-col items-center w-full p-[10px] bg-background-secondary")
                .child(div("flex flex-wrap gap-[10px] justify-start").w(width).children(servers[..shown].iter().map(|server| card(server))))
                .when(servers.len() > 6, |el| {
                    let arrow = "min-w-[16px] min-h-[16px] bg-[url('/btn_fold_person.svg')] bg-no-repeat bg-position-[0_0] group-hover:bg-position-[-16px_0] group-active:bg-position-[-32px_0]";
                    el.child(
                        div("group relative flex gap-[5px] items-center justify-center w-fit p-[5px] mt-[8px] mb-[16px] cursor-pointer bg-background border border-border rounded-[5px] hover:bg-hover")
                            .child(div(arrow).class_if(is_expanded, "transform-[rotate(180deg)]"))
                            .text(t(if is_expanded { "view-less" } else { "view-more" }))
                            .click(move |app, _| app.win().toggle(title)),
                    )
                }),
        )
}

fn card(server: &Server) -> El {
    let id = server.id;
    div("flex items-center w-[270px] h-[90px] p-[10px] cursor-pointer bg-background border border-border")
        .key(id)
        .child(image(server.avatar.clone(), "w-[70px] h-[70px]"))
        .child(
            div("flex flex-1 flex-col justify-between h-full ml-[10px] truncate")
                .child(div("truncate text-text-link").text(server.name.clone()))
                .child(
                    div("flex items-center text-text-color-quaternary")
                        .when(server.is_owned, |el| el.child(div("w-[13px] h-[15px] mr-[2px] bg-[url('/icon_creator.svg')] bg-contain bg-no-repeat")))
                        .text(format!("ID: {}", server.display_id)),
                )
                .child(div("flex items-center h-[13px] text-text-color-quaternary").text(server.slogan.clone()))
                .when(server.is_recommended, |el| el.child(div("flex items-center h-[13px] text-text-color-quaternary").text(format!("{}: {}", t("online"), server.online)))),
        )
        .click(move |app, _| app.join_server(id))
        .menu(move |app, event| {
            let menu = card_menu(app, id);
            app.win().menu = Some(Menu::at_pointer(event, menu));
        })
}

fn card_menu(app: &App, id: crate::data::Id) -> Vec<super::menu::Item> {
    let Some(server) = app.store.server_by_id(id) else { return Vec::new() };
    let is_member = (permission::MEMBER..permission::SERVER_OWNER).contains(&server.permission);
    Items::default()
        .add(item("join-server", move |app, _: &Event| app.join_server(id)))
        .add(item("view-server-info", move |app, _| app.open(Popup::ServerSetting(id))))
        .add_if(
            !server.is_recommended,
            item(if server.is_favorite { "unfavorite" } else { "favorite" }, move |app, _| toggle_favorite(app, id))
                .icon(if server.is_favorite { "channel/icon_uncollect.svg" } else { "channel/icon_collect.svg" }),
        )
        .add_if(is_member, item("terminate-self-membership", move |app, _| app.open(Popup::terminate_self(id))))
        .build()
}

pub fn toggle_favorite(app: &mut App, id: crate::data::Id) {
    app.store.toggle_favorite(id);
}

/// The picture of an announcement, as large as its place allows.
fn poster(address: &str) -> El {
    div("w-full h-full bg-no-repeat bg-center bg-contain").bg_image(address.to_owned())
}

fn announcement_view(announcement: &Announcement) -> El {
    let category = match announcement.category.as_str() {
        "update" => "text-badge-update bg-badge-update-bg border-badge-update",
        "system" => "text-badge-system bg-badge-system-bg border-badge-system",
        "event" => "text-badge-event bg-badge-event-bg border-badge-event",
        _ => "text-badge-general bg-badge-general-bg border-badge-general",
    };
    let close = |app: &mut App, _: &Event| app.win().set("announcement", 0);
    div("fixed top-0 left-0 z-1000 flex items-center justify-center w-full h-full bg-overlay-backdrop")
        .child(
            div("flex flex-col w-[60%] h-[80%] px-[10px] overflow-y-auto bg-background border border-border rounded-[5px] shadow-drop")
                .child(
                    div("sticky z-100 flex flex-row gap-[10px] shrink-0 items-center justify-start py-[10px] text-[16px] font-bold bg-background border-b border-b-border")
                        .child(div("min-w-[50px] px-[10px] py-[5px] text-center border-2 rounded-[5px]").class(category).text(t(&announcement.category)))
                        .child(div("flex-5 text-[16px]").text(announcement.title.clone()))
                        .child(div("flex-1 text-[12px] text-text-color-quinary text-right").text(time::date(announcement.at))),
                )
                .when(!announcement.image.is_empty(), |el| el.child(div("shrink-0 w-full aspect-[3/1] bg-banner-background").child(poster(&announcement.image))))
                .child(div("flex-1 p-[10px]").child(markdown::official(&announcement.content)))
                .click(|_, _| {}),
        )

        .click(close)
}
