//! The screens of the main window. A screen is a function from the state to a tree of elements;
//! it changes nothing itself, only its handlers do.

mod auth;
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

pub use server::channel_name;

use crate::{
    app::{App, Screen, Window},
    dom::{El, Event, div, image},
    i18n::{self, t},
    popups::Popup,
    text::rich::Look,
    theme::{self, Header},
};
use menu::{Items, Menu, item, submenu};

/// How messages look until the user chooses something else.
pub const MESSAGE_LOOK: Look =
    Look { size: Some(13.0), color: Some(Color32::BLACK), font: None, bold: false, italic: false, underline: false, strike: false, code: false, side: None };

pub const MINIMIZE: &str = "shrink-0 w-[20px] h-[20px] cursor-pointer bg-no-repeat bg-cover bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0] bg-[url('/Button_Minsize.png')]";
pub const MAXIMIZE: &str = "shrink-0 w-[20px] h-[20px] cursor-pointer bg-no-repeat bg-cover bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0] bg-[url('/Button_Maxsize.png')]";
pub const RESTORE: &str = "shrink-0 w-[20px] h-[20px] cursor-pointer bg-no-repeat bg-cover bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0] bg-[url('/Button_Restore.png')]";
pub const CLOSE: &str = "shrink-0 w-[20px] h-[20px] cursor-pointer bg-no-repeat bg-cover bg-position-[0_0] hover:bg-position-[-20px_0] active:bg-position-[-40px_0] bg-[url('/Button_Close.png')]";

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
pub fn title_bar(height: &str) -> El {
    themed(div("relative z-10 flex justify-between shrink-0 text-secondary-color bg-main-color bg-no-repeat bg-position-[0_0] bg-cover").class(height).window_drag())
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
            _ if app.is_offline() => div("flex flex-1 items-center justify-center w-full").child(div("min-w-[35px] min-h-[35px] bg-[url('/loading.gif')] bg-no-repeat bg-center bg-auto rounded-[50%]")),
            Screen::Friends => friends::view(app, window),
            Screen::Server => server::view(app, window),
            _ => home::view(app, window),
        })
        .when(app.joining.is_some(), |el| el.child(joining(app)))
}

fn header(app: &App) -> El {
    let user = &app.store.user;
    let name = "max-w-[150px] max-h-[26px] px-[2px] truncate text-[12px] font-bold leading-[16px] text-text-color [text-shadow:0_0_4px_var(--header-text-glow)] cursor-pointer \
                hover:[text-shadow:0_0_4px_var(--header-text-glow-hover)] hover:bg-header-hover hover:rounded-[3px] active:bg-header-active";
    let tabs = [(Screen::Home, t("home")), (Screen::Friends, t("friends")), (Screen::Server, app.store.current_server().name)];
    let has_notification = !app.store.friend_applications.is_empty() || !app.store.invitations.is_empty();
    let is_maximized = app.is_maximized;
    title_bar("min-h-[40px]")
        .child(
            div("flex flex-row gap-[5px] items-center justify-between px-[10px]")
                .child(div("min-w-[18px] min-h-[18px] bg-[url('/rc_logo_small.png')] bg-no-repeat bg-center"))
                .child(div(name).text(user.name.clone()).click(|app, _| app.open(Popup::UserInfo(app.store.user.id))))
                .child(
                    div("group relative flex p-[2px] cursor-pointer hover:bg-header-hover hover:rounded-[3px] active:bg-header-active")
                        .child(div("min-w-[13px] min-h-[13px] bg-[url('/user_state.png')] bg-no-repeat").bg_pos(-13.0 * user.status.column(), 0.0))
                        .child(div("min-w-[8px] min-h-[13px] ml-[5px] bg-[url('/state_triangle.png')] bg-no-repeat bg-position-[0_4px] group-hover:bg-position-[-9px_4px] group-active:bg-position-[-18px_4px]"))
                        .click(|app, event| app.win().menu = Some(Menu::status(event))),
                ),
        )
        .child(
            div("flex items-end mr-auto ml-[5%]")
                .children(tabs.into_iter().filter(|(screen, _)| *screen != Screen::Server || app.store.server.is_some()).map(|(screen, label)| tab(app, screen, label))),
        )
        .child(
            div("flex gap-[5px] items-center justify-end min-w-fit mr-[10px]")
                .child(div("w-[28px] h-[28px] cursor-pointer bg-no-repeat bg-cover bg-position-[0_0] bg-[url('/gift.png')] hover:bg-position-[-28px_0] active:bg-position-[-56px_0]"))
                .child(div("w-[28px] h-[28px] cursor-pointer bg-no-repeat bg-cover bg-position-[0_0] bg-[url('/game.png')] hover:bg-position-[-28px_0] active:bg-position-[-56px_0]"))
                .child(
                    div("relative w-[24px] h-[24px] cursor-pointer bg-no-repeat bg-cover bg-position-[0_0] bg-[url('/icon_notice.png')] hover:bg-position-[-24px_0] active:bg-position-[-48px_0]")
                        .child(
                            div("absolute top-0 left-0 w-[24px] h-[24px] bg-[url('/icon_notice_overlay.png')] bg-no-repeat bg-cover")
                                .class(if has_notification { "bg-position-[-24px_0]" } else { "bg-position-[0_0]" }),
                        )
                        .click(|app, event| app.win().menu = Some(Menu::notifications(event))),
                )
                .child(div("w-[2px] h-[19px] bg-[url('/mf_spliter.png')] bg-no-repeat bg-cover"))
                .child(
                    div("w-[20px] h-[20px] cursor-pointer bg-no-repeat bg-cover bg-position-[0_0] bg-[url('/BtnMenu.png')] hover:bg-position-[-20px_0] active:bg-position-[-40px_0]")
                        .click(|app, event| app.win().menu = Some(Menu::below_left(event, main_menu()))),
                )
                .child(div(MINIMIZE).click(minimize))
                .child(div(if is_maximized { RESTORE } else { MAXIMIZE }).click(toggle_maximized))
                .child(div(CLOSE).click(close_window)),
        )
}

fn main_menu() -> Vec<menu::Item> {
    let web = |key: &str, path: &'static str| item(key, move |_, event| open_url(&event.ctx, &format!("https://ricecall.com{path}")));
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
        .add(submenu("help-center", help))
        .add(item("network-diagnosis", |app, _| app.open(Popup::NetworkDiagnosis)))
        .add(item("logout", |app, event| app.log_out(&event.ctx, None)).icon("exit.png"))
        .add(item("exit", |_, event| event.ctx.send_viewport_cmd_to(eframe::egui::ViewportId::ROOT, ViewportCommand::Close)))
        .build()
}

pub fn open_url(ctx: &Context, url: &str) {
    ctx.open_url(eframe::egui::OpenUrl::new_tab(url));
}

fn tab(app: &App, screen: Screen, label: String) -> El {
    let is_selected = app.screen == screen;
    let edge = "absolute top-0 z-2 w-[10px] h-[30px] bg-[url('/tab_item_mainframe.png')] bg-no-repeat";
    let (left, right) = if is_selected { ("left-0 bg-position-[0_-32px]", "right-0 bg-position-[-11px_-32px]") } else { ("left-0 bg-position-[0_0]", "right-0 bg-position-[0_0]") };
    div("relative flex items-center justify-center w-max max-w-[200px] h-[30px] px-[13px] overflow-hidden text-[14px] whitespace-nowrap cursor-pointer")
        .key(label.clone())
        .child(div(edge).class(left))
        .child(div("relative z-1 w-full mx-[20px] truncate text-center").class(if is_selected { "text-main-color" } else { "text-secondary-color" }).text(label))
        .child(div("absolute bottom-0 left-[10px] right-[10px] h-[30px]").class_if(is_selected, "bg-background"))
        .when(screen == Screen::Server, |el| {
            el.child(div("relative z-2 min-w-[12px] min-h-[12px] cursor-pointer").paint(paint_cross).click(|app, _| {
                app.store.leave_server();
                app.screen = Screen::Home;
            }))
        })
        .child(div(edge).class(right))
        .click(move |app, _| app.screen = screen)
}

/// The round close button of the voice-group tab.
fn paint_cross(painter: &eframe::egui::Painter, rect: Rect) {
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
        div("relative flex flex-col items-center justify-center w-[300px] h-[100px] bg-background rounded-[3px] shadow-box-shadow")
            .child(div("mt-[5px] text-center").text(crate::i18n::tf("connecting-server", &[&id])))
            .child(div("w-[256px] h-[12px] mt-[15px] bg-[url('/icon_loading.gif')] bg-contain"))
            .child(
                div("absolute top-[5px] right-[6px] w-[18px] h-[18px] cursor-pointer bg-[url('/loading_close.png')] bg-position-[0_0] bg-cover hover:bg-position-[-18px_0] active:bg-position-[-36px_0]")
                    .click(|app, _| app.joining = None),
            ),
    )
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
    if app.search_at.is_some_and(wait) {
        app.search_servers_now(false);
    }
    if app.store.action_ends_at.is_some_and(|at| wait(now + (at - crate::data::time::now()) as f64)) {
        app.store.action_ends_at = None;
        app.store.action_message = None;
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

/// Avatar with the pixel frame of the friends page.
pub fn framed_avatar(name: &str) -> El {
    div("relative w-[40px] h-[40px] shrink-0")
        .child(image(name, "w-[40px] h-[40px]"))
        .child(div("absolute -top-px -left-px z-1 w-[42px] h-[42px] bg-[url('/win_border.png')] bg-no-repeat bg-cover"))
}
