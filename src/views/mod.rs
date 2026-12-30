//! The screens of the main window. A screen is a function from the state to a tree of elements;
//! it changes nothing itself, only its handlers do.

mod auth;
pub mod channel;
pub mod emoji;
mod friends;
mod home;
pub mod markdown;
pub mod menu;
pub mod messages;
pub mod server;
pub mod settings;
pub mod widgets;

use eframe::egui::{Color32, Context, Rect, Stroke, ViewportCommand, vec2};

pub use auth::use_fields;
pub use server::{Dragged, channel_name};

use crate::{
    app::{App, Screen, Window},
    dom::{El, Event, div, image},
    i18n::{self, t},
    popups::Popup,
    text::rich::Look,
    theme::{self, Header},
};
use menu::{Items, Menu, item, submenu};

pub const WEBSITE: &str = "https://ricecall.com";

/// How messages look until the user chooses something else. Without a size they are as large as the reader wants all texts to be.
pub const MESSAGE_LOOK: Look =
    Look { size: None, color: Some(Color32::BLACK), font: None, bold: false, italic: false, underline: false, strike: false, code: false, side: None };

/// The buttons of a title bar: a normal, a hovered and a pressed picture side by side.
pub const MINIMIZE: &str = "shrink-0 w-[20px] h-[20px] cursor-pointer bg-no-repeat bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0] bg-[url('/Button_Minsize.png')]";
pub const MAXIMIZE: &str = "shrink-0 w-[20px] h-[20px] cursor-pointer bg-no-repeat bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0] bg-[url('/Button_Maxsize.png')]";
pub const RESTORE: &str = "shrink-0 w-[20px] h-[20px] cursor-pointer bg-no-repeat bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0] bg-[url('/Button_Restore.png')]";
pub const CLOSE: &str = "shrink-0 w-[20px] h-[20px] cursor-pointer bg-no-repeat bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0] bg-[url('/Button_Close.png')]";

pub fn minimize(_: &mut App, event: &Event) {
    event.ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
}

pub fn toggle_maximized(_: &mut App, event: &Event) {
    let is_maximized = event.ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    event.ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
}

/// Closes the window the handler belongs to. Closing the main window ends the program, unless the settings keep it in the tray.
pub fn close_window(app: &mut App, event: &Event) {
    if app.win().id == 0 && app.settings.is("closeToTray") && app.has_tray() {
        app.set_hidden(&event.ctx, true);
    } else {
        event.ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

/// The coloured bar at the top of every window. It moves the window when dragged.
pub fn title_bar(classes: &str) -> El {
    themed(div("relative z-10 flex shrink-0 items-center bg-main-color bg-no-repeat bg-position-[0_0] bg-cover").class(classes).window_drag())
}

/// Puts the picture or gradient of the theme behind an element.
pub fn themed(el: El) -> El {
    match theme::current().header {
        Header::Plain => el,
        Header::Image(name) => el.bg_image(name),
        Header::Gradient(top, bottom) => el.gradient(top, bottom),
    }
}

pub fn root(app: &App, window: &Window) -> El {
    if app.screen.is_auth() {
        return auth::view(app, window);
    }
    div("relative flex flex-col w-full h-full bg-background overflow-hidden")
        .child(header(app))
        .child(match app.screen {
            _ if app.is_offline() => {
                div("flex flex-1 items-center justify-center w-full").child(div("min-w-[35px] min-h-[35px] bg-[url('/loading.gif')] bg-no-repeat bg-center bg-auto rounded-[50%]"))
            }
            Screen::Friends => friends::view(app, window),
            Screen::Server => server::view(app, window),
            _ => home::view(app, window),
        })
        .when(app.joining.is_some(), |el| el.child(joining(app)))
        .when(app.store.favorite_added_at.is_some(), |el| el.child(favorite_tip(app)))
        .when_some(app.notice, |el, (id, since)| el.child(notice_window(app, id, since)))
        .when(!app.is_maximized, |el| el.child(div("window-frame")))
}

fn header(app: &App) -> El {
    let user = &app.store.user;
    let name = "relative -top-[2px] min-w-[30px] max-w-[200px] h-[26px] pr-[2px] pl-[3px] truncate text-[12px] font-bold leading-[26px] text-title-color cursor-pointer \
                [text-shadow:0_0_4px_var(--header-text-glow)] hover:[text-shadow:0_0_4px_var(--header-text-glow-hover)] hover:bg-header-hover hover:rounded-[3px] active:bg-header-active";
    let has_notification = !app.store.friend_applications.is_empty() || !app.store.invitations.is_empty();
    title_bar("h-[43px] min-h-[43px] pt-[3px] pr-[11px] pl-[2px] text-secondary-color")
        // Takes the space that the tabs leave, up to its full width.
        .child(
            div("flex flex-1 items-center max-w-[285px] pl-[10px]")
                .child(div("relative -top-px shrink-0 w-[20px] h-[20px] mr-[5px] bg-[url('/rc_logo_small.png')] bg-no-repeat bg-center"))
                .child(div(name).text(user.name.clone()).click(|app, _| app.open(Popup::UserInfo(app.store.user.id))))
                .child(
                    div("group relative -top-px flex shrink-0 items-center w-[30px] h-[24px] pt-[2px] pl-[5px] -ml-[2px] cursor-pointer hover:bg-header-hover hover:rounded-[3px] active:bg-header-active")
                        .child(div("w-[13px] h-[14px] bg-[url('/user_state.png')] bg-no-repeat").bg_pos(-13.0 * user.status.column(), 0.0))
                        .child(div("absolute top-[8px] right-0 w-[9px] h-[7px] bg-[url('/state_triangle.png')] bg-no-repeat bg-position-[0_0] group-hover:bg-position-[-9px_0] group-active:bg-position-[-18px_0]"))
                        .click(|app, event| app.win().menu = Some(Menu::status(event))),
                ),
        )
        .child(
            div("flex self-end min-w-0 mr-auto")
                .child(tab(app, Screen::Home, t("home")))
                .child(tab(app, Screen::Friends, t("friends")))
                .when(app.store.server.is_some() && (app.entered.is_some() || !app.store.is_live()), |el| el.child(tab(app, Screen::Server, app.store.current_server().name))),
        )
        .child(
            div("flex shrink-0 gap-[6px] items-center")
                // The gifts and the games do not exist yet.
                .child(div("w-[28px] h-[28px] bg-[url('/gift.png')] bg-position-[-84px_0]"))
                .child(div("w-[28px] h-[28px] bg-[url('/game.png')] bg-position-[-84px_0]"))
                .child(
                    div("group flex items-center justify-center w-[28px] h-[28px] cursor-pointer")
                        .child(
                            div("w-[24px] h-[24px] bg-[url('/icon_notice.png')] bg-no-repeat bg-position-[0_0] group-hover:bg-position-[-24px_0] group-active:bg-position-[-48px_0]").child(
                                div("w-[24px] h-[24px] bg-[url('/icon_notice_overlay.png')] bg-no-repeat")
                                    .class(if has_notification { "bg-position-[-24px_0]" } else { "bg-position-[0_0]" }),
                            ),
                        )
                        .click(|app, event| app.win().menu = Some(Menu::notifications(event))),
                )
                .child(div("w-[2px] h-[19px] mr-[5px] ml-[6px] bg-[url('/mf_spliter.png')] bg-no-repeat"))
                .child(
                    div("w-[20px] h-[20px] cursor-pointer bg-[url('/BtnMenu.png')] bg-no-repeat bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0]")
                        .click(|app, event| app.win().menu = Some(Menu::below_left(event, main_menu()))),
                ),
        )
        .child(
            div("flex shrink-0 gap-[5px] items-center ml-[5px]")
                .child(div(MINIMIZE).click(minimize))
                .child(div(if app.is_maximized { RESTORE } else { MAXIMIZE }).click(toggle_maximized))
                .child(div(CLOSE).click(close_window)),
        )
}

fn main_menu() -> Vec<menu::Item> {
    let web = |key: &str, path: &'static str| item(key, move |_, event| open_url(&event.ctx, &format!("{WEBSITE}{path}")));
    let help = vec![
        web("faq", "/#faq"),
        web("agreement", "/terms"),
        web("specification", "/rules"),
        web("contact-us", "/contact"),
        item("about-ricecall", |app, _| app.open(Popup::AboutUs)),
    ];
    let languages = i18n::LOCALES.iter().map(|(code, name)| menu::named(*name, move |app, event| app.set_locale(&event.ctx, code))).collect();
    Items::default()
        .add(item("system-setting", |app, _| app.open(Popup::SystemSetting)).icon("set.png"))
        .add(item("change-theme", |app, _| app.open(Popup::ChangeTheme)).icon("skin.png"))
        .add(web("feedback", "/feedback").icon("message.png"))
        .add(submenu("language-select", languages))
        .add(submenu("help-center", help).icon("help.png"))
        .add(item("network-diagnosis", |app, _| app.open(Popup::NetworkDiagnosis)))
        .add(item("logout", |app, event| app.log_out(&event.ctx, None)).icon("exit.png"))
        .add(item("exit", |_, event| event.ctx.send_viewport_cmd_to(eframe::egui::ViewportId::ROOT, ViewportCommand::Close)))
        .build()
}

pub fn open_url(ctx: &Context, url: &str) {
    ctx.open_url(eframe::egui::OpenUrl::new_tab(url));
}

fn tab(app: &App, screen: Screen, label: String) -> El {
    let is_server = screen == Screen::Server;
    let is_selected = app.screen == screen;
    div("main-tab")
        .key(screen as u8)
        .class_if(is_server, "shrink max-w-[200px] px-[26px]")
        .class_if(is_selected, "selected")
        // On a screen scaled to 125% or 150% the title bar would show through between the parts of the picture and above the page.
        .when(is_selected, |el| el.child(div("absolute top-[2px] right-[7px] -bottom-px left-[7px] -z-1 bg-main-tab-selected")))
        .child(div("truncate").text(label))
        .when(is_server, |el| {
            el.child(div("absolute right-[10px] w-[12px] h-[12px] rounded-[50%] cursor-pointer").paint(paint_cross).click(|app, _| {
                app.store.leave_server();
                app.screen = Screen::Home;
            }))
        })
        .click(move |app, _| app.screen = screen)
}

/// The round close button of the voice-group tab.
fn paint_cross(painter: &eframe::egui::Painter, rect: Rect) {
    painter.add(eframe::egui::Shadow { offset: [0, 0], blur: 2, spread: 0, color: theme::color("tab-close-shadow") }.as_shape(rect, rect.width() / 2.0));
    painter.circle_filled(rect.center(), rect.width() / 2.0, theme::color("main-color"));
    let arm = rect.width() * 5.0 / 24.0;
    let stroke = Stroke::new(rect.width() * 4.0 / 24.0, theme::color("text-inverse"));
    for direction in [vec2(1.0, 1.0), vec2(1.0, -1.0)] {
        painter.line_segment([rect.center() - direction * arm, rect.center() + direction * arm], stroke);
    }
}

/// Shown while a voice group is being entered.
fn joining(app: &App) -> El {
    let id = app.joining.and_then(|(id, _)| app.store.server_by_id(id)).map(|server| server.display_id.clone()).unwrap_or_default();
    div("fixed top-0 left-0 z-1 flex items-center justify-center w-full h-full").child(
        div("floating relative flex flex-col items-center w-[300px] h-[100px] pt-[25px] bg-card-background rounded-[2px] outline-list-border")
            .child(div("max-w-full px-[24px] truncate leading-[20px]").text(crate::i18n::tf("connecting-server", &[&id])))
            .child(div("shrink-0 w-[256px] h-[12px] mt-[15px] bg-[url('/icon_loading.gif')]"))
            .child(close_picture().class("absolute top-[5px] right-[6px]").click(|app, _| app.joining = None)),
    )
}

/// Tells for a while that a voice group is a favourite now.
fn favorite_tip(app: &App) -> El {
    let (width, height) = (256.0, 70.0);
    div("fixed z-10000 flex gap-[5px] items-center px-[10px] py-[12px] leading-[15px] bg-card-background rounded-[3px] frame-[toolwindow_bg.png,3_fill]")
        .w(width)
        .h(height)
        .left((app.main_size.x - width) / 2.0)
        .top((app.main_size.y - height) / 2.0)
        .child(div("shrink-0 w-[16px] h-[16px] bg-[url('/pic_ok.png')] bg-contain"))
        .child(div("flex-1 min-w-0").text(t("favorite-success")))
}

/// How many seconds that tip stays.
const FAVORITE_TIP: f64 = 3.0;

/// How long a notice of the system rises or sinks, and when the next one comes after it was closed.
const NOTICE_MOVES: f64 = 1.0;
const NEXT_NOTICE: f64 = 2.0;

/// A notice of the system. It rises from below the window and stands above the row with the microphone, at the same place on every page.
fn notice_window(app: &App, id: i64, since: f64) -> El {
    let (height, below) = (196.0, 65.0);
    let moved = ((app.now - since) / NOTICE_MOVES).clamp(0.0, 1.0) as f32;
    let shown = if app.store.closed_notices.contains(&id) { 1.0 - moved } else { moved };
    let content = app.store.notices.iter().find(|notice| notice.id == id).map(|notice| notice.content.as_str()).unwrap_or_default();
    div("fixed z-10000 flex flex-col w-[334px] h-[196px] p-[3px] bg-[url('/notify_bg.png')]")
        .left(app.main_size.x - 334.0 - 10.0)
        .top(app.main_size.y - (height + below) * shown)
        .child(
            div("flex shrink-0 items-center h-[25px] px-[5px] py-px before:shrink-0 before:w-[20px] before:h-[20px] before:bg-[url('/rc_logo_small.png')] before:bg-no-repeat before:bg-center")
                .child(div("flex-1 min-w-0 px-[3px] truncate").text(t("system-notify")))
                .child(close_picture().click(move |app, _| {
                    if app.store.closed_notices.insert(id) {
                        app.notice = Some((id, app.now));
                    }
                })),
        )
        .child(div("flex-1 min-h-0 mt-[15px] mb-[5px] px-[15px] overflow-y-auto").key("notice").child(markdown::fixed(content)))
}

/// Which notice of the system is shown.
fn follow_notices(app: &mut App, ctx: &Context) {
    let newest = app.store.shown_notice().map(|notice| notice.id);
    if let Some((id, since)) = app.notice {
        if !app.store.closed_notices.contains(&id) {
            // A newer one takes its place at once.
            app.notice = newest.map(|newest| (newest, since));
        } else if app.now - since >= NEXT_NOTICE {
            app.notice = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(NEXT_NOTICE - (app.now - since)));
        }
    }
    if app.notice.is_none() {
        app.notice = newest.map(|id| (id, app.now));
    }
    if app.notice.is_some_and(|(_, since)| app.now - since < NOTICE_MOVES) {
        ctx.request_repaint();
    }
}

/// The cross in the corner of small windows inside the main one.
fn close_picture() -> El {
    div("shrink-0 w-[18px] h-[18px] cursor-pointer bg-[url('/loading_close.png')] bg-position-[0_0] hover:bg-position-[-18px_0] active:bg-position-[-36px_0]")
}

/// Things that happen after a while: the made-up waiting times and the hover cards.
pub fn tick(app: &mut App, ctx: &Context) {
    let now = app.now;
    let wait = |at: f64| {
        let is_due = now >= at;
        if !is_due {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((at - now).clamp(0.01, 60.0)));
        }
        is_due
    };
    if app.mixing_in.is_some() && app.screen == Screen::Server {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(channel::MIXING_FRAME));
    }
    if app.recording_since.is_some() {
        // Its length is shown.
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    if app.screen == Screen::LoggingIn && !app.store.is_live() && wait(app.login_done_at) {
        app.go(ctx, Screen::Home);
    }
    if let Some((id, at)) = app.joining
        && wait(at)
    {
        app.joining = None;
        if app.store.is_live() {
            app.give_up_entering();
        } else {
            app.enter_server(id);
        }
    }
    if app.store.favorite_added_at.is_some_and(|at| wait(now + FAVORITE_TIP - crate::data::time::now_ms().saturating_sub(at) as f64 / 1000.0)) {
        app.store.favorite_added_at = None;
    }
    if app.store.is_live() && app.store.user.id != 0 && !app.screen.is_auth() && wait(app.news_at) {
        app.load_news();
    }
    if app.search_at.is_some_and(wait) {
        app.search_again();
    }
    if app.store.action_ends_at.is_some_and(|at| wait(now + (at - crate::data::time::now()) as f64)) {
        app.store.action_ends_at = None;
        app.store.action_message = None;
    }
    if !app.screen.is_auth() {
        follow_notices(app, ctx);
    }
}

/// A picture of the service in its own proportions, at most as large as `max`.
pub fn web_picture(address: &str, max: eframe::egui::Vec2) -> El {
    let size = crate::assets::web_size(address).unwrap_or_default();
    let scale = (max / size.max(vec2(1.0, 1.0))).min_elem().min(1.0);
    image(address.to_owned(), "shrink-0").w(size.x * scale).h(size.y * scale)
}

/// Shows a picture over the whole window until the next click.
pub fn picture_viewer(address: &str, size: eframe::egui::Vec2) -> El {
    div("fixed top-0 left-0 z-10000 flex items-center justify-center w-full h-full bg-overlay-backdrop cursor-pointer")
        .child(web_picture(address, size * 0.9))
        .click(|app, _| app.win().picture = None)
}
