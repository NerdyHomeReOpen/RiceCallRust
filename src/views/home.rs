//! Home page: announcements, recommended and own voice groups, search.

use super::{
    markdown,
    menu::{Items, Menu, item, planned},
};
use crate::{
    app::{App, Window},
    data::{Announcement, Server, permission, time},
    dom::{El, Event, div, image, input, txt},
    i18n::{t, tf},
    popups::Popup,
};

const SLIDE_SECONDS: f64 = 8.0;
const MAX_WIDTH: f32 = 808.0;
const PAGE: &str = "relative flex flex-col gap-[20px] items-center justify-start w-full h-full max-h-full px-[5px] pt-[26px] pb-[20px] overflow-y-scroll bg-home-background";
const SLIDE: &str = "relative flex flex-col items-center justify-center shrink-0 w-full h-full text-[36px] font-black text-text-color-tertiary text-center bg-banner-background";

pub fn view(app: &App, window: &Window) -> El {
    let is_personal = window.is("home-personal");
    let own = |is_shown: fn(&&Server) -> bool| app.store.servers.iter().filter(is_shown).collect::<Vec<_>>();
    let recommended = |is_official: bool| app.store.recommended.iter().filter_map(|id| app.store.server_by_id(*id)).filter(|server| server.is_official == is_official).collect::<Vec<_>>();
    let recent = || {
        let mut servers = own(|server| server.is_recent);
        servers.sort_by_key(|server| std::cmp::Reverse(server.last_visit));
        servers
    };
    let page = if is_personal {
        div(PAGE)
            .key("personal")
            .child(server_list(window, "recent-servers", false, recent()))
            .child(server_list(window, "my-servers", false, own(|server| server.permission > permission::GUEST)))
            .child(server_list(window, "favorited-servers", false, own(|server| server.is_favorite)))
    } else {
        div(PAGE)
            .key("home")
            .child(div("w-full max-w-[808px]").child(banner(app, window)))
            .child(server_list(window, "recommend-server", true, recommended(false)))
            .child(server_list(window, "official-server", true, recommended(true)))
    };
    div("relative flex flex-1 flex-col w-full min-w-0 min-h-0")
        .child(header(app, is_personal))
        .child(div("flex flex-1 min-h-0").child(page))
        .when(window.is("announcement"), |el| match app.store.announcements.iter().find(|announcement| announcement.id == window.get("announcement")) {
            Some(announcement) => el.child(announcement_view(announcement)),
            None => el,
        })
}

fn header(app: &App, is_personal: bool) -> El {
    let step = "group flex shrink-0 items-center justify-center w-[25px] h-[25px] cursor-pointer";
    let arrow = "w-[16px] h-[16px] bg-position-[0_0] group-hover:bg-position-[-16px_0] group-active:bg-position-[-32px_0]";
    let (icon, label) = if is_personal { ("back.png", "back") } else { ("icon_person.png", "personal-exclusive") };
    div("top-bar shrink-0 items-center h-[36px] min-h-[36px] px-[5px]")
        .child(div(step).child(div(arrow).bg_image("icon_left_arrow.png")))
        .child(div(step).class("-ml-[2px]").child(div(arrow).bg_image("icon_right_arrow.png")))
        .child(search_bar(app))
        .child(
            div("flex flex-1 items-center justify-center").child(
                div("home-tab")
                    .class_if(!is_personal, "selected")
                    .child(div("w-[16px] h-[16px] bg-[url('/icon_home_page.png')] bg-contain"))
                    .child(txt(t("home")))
                    .click(|app, _| app.win().set("home-personal", 0)),
            ),
        )
        .child(
            div("home-button")
                .child(div("w-[12px] h-[12px] bg-[url('/icon_create.png')]"))
                .child(txt(t("create-server")))
                .click(|app, _| app.open(Popup::CreateServer)),
        )
        .child(
            div("home-button ml-[5px]")
                .key("section")
                .child(div("w-[12px] h-[11px]").bg_image(icon))
                .child(txt(t(label)))
                .click(|app, _| app.win().toggle("home-personal")),
        )
}

fn search_bar(app: &App) -> El {
    let text = app.inputs.get("home/search").trim();
    let found = &app.store.found;
    let servers = |ids: &[crate::data::Id]| -> Vec<&Server> { ids.iter().filter_map(|id| app.store.server_by_id(*id)).collect() };
    let exact = found.exact.and_then(|id| app.store.server_by_id(id));
    let quick = exact.map(|server| {
        div("")
            .child(div("mb-[4px] px-[9px] py-[8px] leading-[16px] text-text-color-secondary bg-floating-selected").text(tf("quick-enter-server", &[&found.query])))
            .child(search_result(server))
    });
    let group = |key: &str, servers: Vec<&Server>| {
        let title = div("h-[32px] mt-px mb-[4px] px-[9px] leading-[32px] truncate text-text-color-secondary").text(t(key));
        (!servers.is_empty()).then(|| div("").child(title).children(servers.into_iter().map(search_result)))
    };
    let groups = [quick, group("personal-exclusive", servers(&found.own)), group("related-search", servers(&found.others))].into_iter().flatten().enumerate();
    div("server-search-box")
        .child(
            div("flex-1 min-w-0")
                // A long placeholder makes the box wider.
                .child(div("h-0 px-[3px] overflow-hidden whitespace-nowrap invisible").text(t("search-server-placeholder")))
                .child(
                    input("home/search", "block w-0 min-w-full h-[20px] px-[3px] text-text-server-search")
                        .placeholder(t("search-server-placeholder"))
                        .hint_color("text-server-search")
                        .change(|app, _| app.search_servers(false))
                        // Closing the dialog about a failure can bring the focus back, and it would open again.
                        .focus(|app, _| app.search_servers(true))
                        .enter(|app, _| {
                            if let Some(id) = app.store.found.exact {
                                app.enter_found(id);
                            }
                        }),
                ),
        )
        .child(if text.is_empty() {
            div("w-[16px] h-[16px] bg-[url('/icon_search.png')] bg-position-[0_0]")
        } else {
            div("w-[13px] h-[13px] cursor-pointer bg-[url('/channel/searchCancel.png')] bg-position-[0_0] hover:bg-position-[-13px_0]").click(|app, _| app.end_search())
        })
        .when(!found.is_empty(), |el| {
            el.child(
                div("floating absolute top-full right-0 left-0 z-10000 w-[220px] max-h-[400px] mt-[4px] p-px overflow-y-auto bg-card-background outline-floating-border rounded-[3px] [&::-webkit-scrollbar]:hidden")
                    // A line stands between them.
                    .children(groups.map(|(index, group)| group.class("pb-[5px]").class_if(index > 0, "relative pt-px before:absolute before:top-0 before:right-[11px] before:left-[15px] before:h-px before:bg-event-line"))),
            )
        })
        .outside(|app, _| {
            if !app.inputs.get("home/search").is_empty() {
                app.end_search();
            }
        })
}

fn search_result(server: &Server) -> El {
    let id = server.id;
    div("flex gap-[10px] items-start h-[42px] px-[9px] py-px cursor-pointer hover:bg-floating-selected")
        .child(image(server.avatar.clone(), "shrink-0 w-[40px] h-[40px]"))
        .child(
            div("flex-1 min-w-0 mt-[-4px] leading-[20px]").child(div("truncate text-text-color-quaternary").text(server.name.clone())).child(
                div("flex gap-[2px] items-center text-floating-note")
                    .child(div("shrink-0 w-[12px] h-[12px] bg-[url('/channel/ID.png')] bg-no-repeat"))
                    .child(div("truncate").text(server.display_id.clone())),
            ),
        )
        .click(move |app, _| app.enter_found(id))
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
    // Without the edges of the page and the scrollbar; the banner is a third as high as wide.
    let width = (app.main_size.x - 22.0).min(MAX_WIDTH);
    // They come in from the sides while the pointer is over the banner.
    let arrow = "absolute top-1/2 z-10 flex items-center justify-center w-[30px] h-[30px] text-[10px] text-text-inverse cursor-pointer bg-overlay-control rounded-[10px] hover:bg-overlay-control-hover \
                 transition-transform duration-200 group-hover:transform-[translateX(0px)]";
    let empty = || div(SLIDE).child(image("ricecall_logo.png", "h-[80px]"));
    let slides: Vec<El> = if count == 0 {
        vec![empty()]
    } else {
        let show = |announcement: &Announcement| {
            let id = announcement.id;
            let slide = if announcement.image.is_empty() { empty().text(announcement.title.clone()) } else { div(SLIDE).child(poster(&announcement.image)) };
            slide.click(move |app, _| app.win().set("announcement", id))
        };
        app.store.announcements.iter().map(show).collect()
    };
    div("group relative flex overflow-hidden rounded-[5px] hover:shadow-soft")
        .h(width / 3.0)
        .child(div("flex flex-row w-full h-full overflow-x-auto [&::-webkit-scrollbar]:hidden").scroll_x(current as f32 * width).children(slides))
        .when(count > 0, |el| {
            el.child(div("absolute bottom-[5px] left-0 right-0 flex gap-[8px] justify-center py-[5px]").children((0..count).map(|index| {
                div("h-[8px] rounded-[4px] cursor-pointer")
                    .class(if index == current { "w-[16px] bg-text-inverse shadow-soft" } else { "w-[8px] bg-overlay-control hover:bg-overlay-control-hover" })
                    .click(move |app, _| show_slide(app, index))
            })))
            .child(div(arrow).class("left-[10px] transform-[translateX(-100px)]").text("◀").click(move |app, _| show_slide(app, (current + count - 1) % count)))
            .child(div(arrow).class("right-[10px] transform-[translateX(100px)]").text("▶").click(move |app, _| show_slide(app, (current + 1) % count)))
        })
}

fn server_list(window: &Window, title: &'static str, is_public: bool, servers: Vec<&Server>) -> El {
    const FOLDED: usize = 6;
    let is_expanded = window.is(title);
    let shown = if is_expanded { servers.len() } else { servers.len().min(FOLDED) };
    div("flex shrink-0 flex-col gap-[10px] items-center w-full max-w-[808px]")
        .child(div("w-full min-h-[22px] text-[18px] font-bold leading-[22px] text-text-section-title").text(t(title)))
        // Always three in a row: in a narrow window the space between them shrinks.
        .child(div("grid grid-cols-[repeat(3,256px)] gap-y-[10px] justify-between w-full").children(servers[..shown].iter().map(|server| card(server, is_public))))
        .when(servers.len() > FOLDED, |el| {
            let arrow = "w-[16px] h-[16px] bg-[url('/btn_fold_person.png')] bg-position-[0_0] group-hover:bg-position-[-16px_0] group-active:bg-position-[-32px_0]";
            el.child(
                div("group expand-button")
                    .child(div(arrow).class_if(is_expanded, "transform-[rotate(180deg)]"))
                    .child(txt(t(if is_expanded { "view-less" } else { "view-more" })))
                    .click(move |app, _| app.win().toggle(title)),
            )
        })
}

/// Those that the App recommends show how many people are there, those of the user who owns them.
fn card(server: &Server, is_public: bool) -> El {
    let id = server.id;
    div("flex items-center w-[256px] h-[84px] p-[9px] cursor-pointer bg-card-background border border-card-border")
        .key(id)
        .child(image(server.avatar.clone(), "shrink-0 w-[60px] h-[60px]"))
        .child(
            div("flex flex-1 flex-col justify-between min-w-0 h-full ml-[10px] leading-[16px]")
                .child(div("truncate text-text-link").text(server.name.clone()))
                .child(
                    div("flex items-center text-text-color-quaternary")
                        .when(server.is_owned && !is_public, |el| el.child(div("w-[13px] h-[15px] mr-[2px] bg-[url('/icon_creator.png')] bg-contain bg-no-repeat")))
                        .child(txt(format!("ID: {}", server.display_id))),
                )
                .child(div("min-h-[16px] truncate text-text-color-quaternary").text(server.slogan.clone()))
                .when(is_public, |el| el.child(div("truncate text-text-color-quaternary").text(format!("{}: {}", t("online"), server.online)))),
        )
        .click(move |app, _| app.join_server(id))
        .menu(move |app, event| {
            let menu = card_menu(app, id, is_public);
            app.win().menu = Some(Menu::at_pointer(event, menu));
        })
}

fn card_menu(app: &App, id: crate::data::Id, is_public: bool) -> Vec<super::menu::Item> {
    let Some(server) = app.store.server_by_id(id) else { return Vec::new() };
    let is_member = (permission::MEMBER..permission::SERVER_OWNER).contains(&server.permission);
    Items::default()
        .add(item("join-server", move |app, _: &Event| app.join_server(id)))
        .add(item("view-server-info", move |app, _| app.open(Popup::ServerSetting(id))))
        .add_if(
            !is_public,
            item(if server.is_favorite { "unfavorite" } else { "favorite" }, move |app, _| toggle_favorite(app, id))
                .icon(if server.is_favorite { "channel/icon_uncollect.png" } else { "channel/icon_collect.png" }),
        )
        .add_if(is_member && !is_public, item("terminate-self-membership", move |app, _| app.open(Popup::terminate_self(id))))
        .add_if(!is_public, planned("remove-server-from-list"))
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
        "general" => "text-badge-general bg-badge-general-bg border-badge-general",
        _ => "text-text-color-quaternary bg-hover border-border",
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
