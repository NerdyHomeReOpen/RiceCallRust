//! Login, registration and the choice between the official and the test service.

use eframe::egui::Context;

use crate::{
    app::{App, Screen, Window},
    dom::{El, Event, div, input, txt},
    i18n::{t, tf},
    popups::Popup,
    views::widgets::checkbox,
};

pub fn view(app: &App, window: &Window) -> El {
    div("relative flex flex-col w-full h-full bg-background overflow-hidden")
        .child(header(app.screen == Screen::Register))
        .child(match app.screen {
            Screen::Register => register(app, window),
            Screen::ChangeEnvironment => change_environment(),
            screen => login(app, window, screen == Screen::LoggingIn),
        })
        .child(div("window-frame"))
}

fn header(is_register: bool) -> El {
    super::title_bar("justify-between h-[38px] text-secondary-color")
        .class(if is_register { "pr-[5px] pb-px pl-[6px]" } else { "pt-px pr-[11px] pl-[11px]" })
        .child(
            div("flex gap-px items-center min-w-0")
                .child(div("min-w-[18px] min-h-[18px] bg-[url('/rc_logo_small.png')] bg-no-repeat bg-center bg-auto"))
                .child(if is_register {
                    div("px-[3px] truncate text-[12px] text-title-color").text(t("register-account"))
                } else {
                    div("w-[80px] h-[24px] ml-[-3px] bg-[url('/login_logo_title.png')] bg-no-repeat bg-center bg-contain")
                }),
        )
        .child(
            div("flex gap-[5px] items-center justify-end min-w-fit")
                .child(div(super::MINIMIZE).click(super::minimize))
                .child(div(super::CLOSE).click(super::close_window)),
        )
}

fn page(body: El, footer: El) -> El {
    div("auth-page").child(div("auth-scroll").child(body)).child(footer)
}

fn login(app: &App, window: &Window, is_loading: bool) -> El {
    let body = div("auth-body").child(div("shrink-0 w-[226px] h-[54px] mt-[40px] mb-[27px] bg-[url('/login_logo.png')]"));
    let body = if is_loading {
        body.child(div("flex shrink-0 items-center h-[30px] mt-[24px] text-[12px] text-text-color-secondary").text(app.inputs.get("login/account")))
            .child(div("flex shrink-0 items-center h-[30px] text-[12px] font-bold text-text-auth-loading").text(format!("{}...", t("logining"))))
            .child(div("shrink-0 w-[256px] h-[12px] bg-[url('/icon_loading.gif')]"))
    } else {
        let label = "flex shrink-0 items-center w-[226px] h-[20px] pl-[3px] text-[12px] text-text-color-secondary";
        body.child(div(label).text(t("account")))
            .child(account_field(app, window))
            .child(div(label).class("mt-[11px]").text(t("password")))
            .child(
                input("login/password", "field shrink-0 w-[226px] h-[31px] px-[4px] text-text-color-secondary")
                    .placeholder(t("please-input-password"))
                    .password()
                    .enter(|app, event| submit(app, &event.ctx)),
            )
            .child(
                div("flex shrink-0 gap-[15px] items-center justify-between w-max min-w-[226px] h-[20px] pr-[10px] pl-[8px] mt-[10px] text-[12px] text-text-auth")
                    .child(div("flex gap-[5px] items-center").child(checkbox(window.is("remember"), |app, _| {
                        let window = app.win();
                        window.toggle("remember");
                        // Automatic login needs a remembered account.
                        if !window.is("remember") {
                            window.set("auto-login", 0);
                        }
                    })).child(txt(t("remember-account"))))
                    .child(div("flex gap-[5px] items-center").child(checkbox(window.is("auto-login"), |app, _| {
                        let window = app.win();
                        window.toggle("auto-login");
                        if window.is("auto-login") {
                            window.set("remember", 1);
                        }
                    })).child(txt(t("auto-login")))),
            )
            .child(div("auth-button mt-[18px]").text(t("login")).click(|app, event| submit(app, &event.ctx)))
    };
    let footer = div("auth-footer")
        .child(
            div("flex gap-[10px] items-center")
                .child(
                    div("auth-link")
                        .child(div("w-[14px] h-[14px] bg-[url('/icon_createaccount.png')]"))
                        .child(txt(t("register-account")))
                        .click(|app, _| app.screen = Screen::Register),
                )
                .child(txt("/"))
                .child(div("auth-link").text(t("change-server")).click(|app, _| app.screen = Screen::ChangeEnvironment)),
        )
        .child(
            div("auth-link")
                .child(div("w-[14px] h-[14px] bg-[url('/icon_getpass.png')]"))
                .child(txt(t("forgot-password")))
                .click(|_, event| super::open_url(&event.ctx, "https://ricecall.com/password/forget")),
        );
    page(body, footer)
}

fn account_field(app: &App, window: &Window) -> El {
    let list = div("absolute top-[30px] left-0 z-1 flex flex-col w-full h-[200px] overflow-y-auto bg-background border border-list-border").children(app.remembered.accounts.iter().map(|account| {
        let (chosen, deleted) = (account.name.clone(), account.name.clone());
        div("relative flex shrink-0 items-center justify-between w-full h-[25px] px-[5px] hover:bg-list-hover")
            .class_if(account.name == app.inputs.get("login/account"), "bg-list-selected")
            .child(txt(account.name.clone()))
            .child(
                div("min-w-[18px] min-h-[18px] cursor-pointer bg-[url('/loading_close.png')] bg-[position:0_0] bg-cover hover:bg-[position:-18px_0] active:bg-[position:-36px_0]")
                    .click(move |app, _| app.delete_account(&deleted)),
            )
            .click(move |app, _| {
                app.choose_account(&chosen);
                app.win().set("accounts", 0);
            })
    }));
    div("group account-box relative flex shrink-0 w-[226px] h-[31px]")
        .child(
            input("login/account", "flex-1 min-w-0 px-[6px] text-text-color-secondary")
                .placeholder(t("please-input-account"))
                .change(|app, text| app.type_account(text))
                .enter(|app, event| submit(app, &event.ctx)),
        )
        .child(div("account-box-button").click(|app, _| app.win().toggle("accounts")))
        .when(window.is("accounts"), |el| el.child(list))
        .outside(|app, _| app.win().set("accounts", 0))
}

/// Shows the waiting screen for a moment, then the main window; no account is checked.
fn submit(app: &mut App, ctx: &Context) {
    if let Some(missing) = ["login/account", "login/password"].into_iter().find(|key| app.inputs.get(key).is_empty()) {
        return app.inputs.focus(missing);
    }
    if app.address.is_some() {
        return app.log_in(ctx);
    }
    app.screen = Screen::LoggingIn;
    app.login_done_at = ctx.input(|i| i.time) + 1.2;
}

/// Something was typed into the field, or it was left.
const USED: i64 = 1;
/// The button was pressed.
const SUBMITTED: i64 = 2;

struct Field {
    name: &'static str,
    label: &'static str,
    placeholder: &'static str,
    hint: &'static str,
    is_password: bool,
}

const FIELDS: [Field; 5] = [
    Field { name: "register/account", label: "account", placeholder: "please-input-account", hint: "account-hint", is_password: false },
    Field { name: "register/password", label: "password", placeholder: "please-input-password", hint: "password-hint", is_password: true },
    Field { name: "register/confirm", label: "confirm-password", placeholder: "please-input-password-again", hint: "repeat-password-hint", is_password: true },
    Field { name: "register/email", label: "email", placeholder: "please-input-email", hint: "email-hint", is_password: false },
    Field { name: "register/name", label: "nickname", placeholder: "please-input-nickname", hint: "nickname-hint", is_password: false },
];

/// Marks the first fields of the registration as left, so that they show what is wrong with them.
pub fn use_fields(app: &mut App, count: usize) {
    for field in FIELDS.iter().take(count) {
        app.main_window_mut().set(field.name, USED);
    }
}

/// The key of what is wrong with a field, with the limits of `shared/limits.ts`.
fn problem(app: &App, name: &str) -> Option<&'static str> {
    let text = app.inputs.get(name);
    let trimmed = text.trim();
    let length = trimmed.chars().count();
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "_.".contains(c);
    match name {
        "register/account" if length == 0 => Some("account-required"),
        "register/account" if length < 4 => Some("account-min-length"),
        "register/account" if length > 16 => Some("account-max-length"),
        "register/account" if !trimmed.chars().all(is_plain) => Some("account-invalid-format"),
        "register/password" if text.is_empty() => Some("password-required"),
        "register/password" if text.chars().count() < 8 => Some("password-min-length"),
        "register/password" if text.chars().count() > 20 => Some("password-max-length"),
        "register/password" if !text.chars().all(|c| c.is_ascii_alphanumeric() || "@$!%*#?&".contains(c)) => Some("password-invalid-format"),
        "register/confirm" if text != app.inputs.get("register/password") => Some("passwords-do-not-match"),
        "register/email" if text.is_empty() => Some("email-required"),
        "register/email" if !is_email(text) => Some("email-invalid-format"),
        "register/name" if length == 0 => Some("username-required"),
        "register/name" if length > 32 => Some("username-max-length"),
        "register/name" if !trimmed.chars().all(|c| c.is_ascii_alphanumeric() || ('\u{4e00}'..='\u{9fa5}').contains(&c)) => Some("username-invalid-format"),
        _ => None,
    }
}

fn is_email(text: &str) -> bool {
    text.split_once('@').is_some_and(|(name, domain)| {
        !name.is_empty() && !domain.contains('@') && domain.split_once('.').is_some_and(|(host, end)| !host.is_empty() && !end.is_empty())
    }) && !text.contains(char::is_whitespace)
}

fn register(app: &App, window: &Window) -> El {
    if app.is_registering {
        let waiting = div("flex flex-col gap-[10px] items-center my-auto")
            .child(div("text-[12px] font-bold text-text-auth-loading").text(format!("{}...", t("registering"))))
            .child(div("w-[256px] h-[12px] bg-[url('/icon_loading.gif')]"));
        return page(waiting, back_to_login());
    }
    let body = div("auth-body justify-evenly")
        .child(div("flex flex-col gap-[6px] w-[610px] max-w-full").children(FIELDS.iter().map(|field| register_field(app, window, field))))
        .child(div("auth-button").text(t("register-now")).click(submit_registration));
    page(body, back_to_login())
}

fn register_field(app: &App, window: &Window, field: &Field) -> El {
    let name = field.name;
    let error = error(app, window, field);
    let is_valid = problem(app, name).is_none() && !app.inputs.get(name).is_empty();
    let text = input(name, "field w-[230px] h-[30px] px-[4px] text-[13px] text-text-auth")
        .class_if(error.is_some(), "invalid")
        .placeholder(t(field.placeholder))
        .hint_color("text-auth-hint")
        .change(move |app, _| app.win().set(name, USED))
        .blur(move |app, _| {
            // What the button said stays until something is typed.
            if app.win().get(name) != SUBMITTED {
                app.win().set(name, USED);
            }
        })
        .enter(submit_registration);
    div("")
        .child(
            div("flex items-center h-[30px]")
                .child(div("w-[200px] pr-[4px] text-[13px] text-text-color-secondary text-right whitespace-nowrap").text(format!("{}：", t(field.label))))
                .child(if field.is_password { text.password() } else { text })
                .when(is_valid, |el| el.child(div("w-[14px] h-[14px] ml-[5px] bg-[url('/status_right.png')]"))),
        )
        .child(
            div("max-w-[400px] py-[3px] ml-[202px] text-[12px] leading-[14px]")
                .class(if error.is_some() { "text-text-field-error" } else { "text-text-auth-hint" })
                .text(t(error.unwrap_or(field.hint))),
        )
}

/// What a field says in red: once something was typed into it or it was left, and after the button was pressed.
fn error(app: &App, window: &Window, field: &Field) -> Option<&'static str> {
    match window.get(field.name) {
        SUBMITTED if app.inputs.get(field.name).trim().is_empty() => Some(field.placeholder),
        USED | SUBMITTED => problem(app, field.name),
        _ => None,
    }
}

/// Shows what is wrong with each field and goes to the first of them, or registers.
fn submit_registration(app: &mut App, event: &Event) {
    for field in &FIELDS {
        app.main_window_mut().set(field.name, SUBMITTED);
    }
    if let Some(wrong) = FIELDS.iter().find(|field| error(app, app.main_window(), field).is_some()) {
        return app.inputs.focus(wrong.name);
    }
    if app.address.is_some() {
        return app.register(&event.ctx);
    }
    let text = tf("message:register-success", &[app.inputs.get("register/email")]);
    app.open(Popup::confirm(text, |app| app.screen = Screen::Login));
}

fn back_to_login() -> El {
    div("auth-footer").child(div("auth-link").text(t("back-to-login")).click(|app, _| app.screen = Screen::Login))
}

fn change_environment() -> El {
    let body = div("auth-body").child(div("shrink-0 w-[226px] h-[54px] mt-[40px] bg-[url('/login_logo.png')]")).child(
        div("flex flex-col gap-[18px] mt-[51px]")
            .child(div("auth-button").text(t("prod-server")).click(|app, _| app.screen = Screen::Login))
            .child(div("auth-button").text(t("test-server")).click(|app, _| {
                app.open(Popup::confirm(t("confirm-change-server-to-dev"), |app| app.screen = Screen::Login));
            })),
    );
    page(body, back_to_login())
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, Pos2, Rect};

    use super::*;
    use crate::dom::Event;

    fn errors(app: &App) -> [Option<&'static str>; 5] {
        std::array::from_fn(|index| error(app, app.main_window(), &FIELDS[index]))
    }

    #[test]
    fn a_field_says_what_is_wrong_once_it_was_used() {
        let event = Event { ctx: Context::default(), pos: Pos2::ZERO, rect: Rect::ZERO, before: Rect::ZERO, is_hover: false };
        let mut app = App::new(&event.ctx);
        app.screen = Screen::Register;
        assert_eq!(errors(&app), [None; 5]);
        app.inputs.set("register/email", "a@b");
        app.main_window_mut().set("register/email", USED);
        app.main_window_mut().set("register/account", USED);
        assert_eq!(errors(&app), [Some("account-required"), None, None, Some("email-invalid-format"), None]);

        submit_registration(&mut app, &event);
        let missing = [Some("please-input-account"), Some("please-input-password"), Some("please-input-password-again"), Some("email-invalid-format"), Some("please-input-nickname")];
        assert_eq!(errors(&app), missing);
        assert_eq!(app.inputs.wanted_focus(), Some("register/account"));

        for (field, text) in [("account", "amy.b"), ("password", "Secret123"), ("confirm", "Secret12"), ("email", "a@b.c"), ("name", "Amy")] {
            app.inputs.set(format!("register/{field}"), text);
        }
        submit_registration(&mut app, &event);
        assert_eq!(errors(&app), [None, None, Some("passwords-do-not-match"), None, None]);
        assert_eq!(app.inputs.wanted_focus(), Some("register/confirm"));
        assert!(app.screen == Screen::Register);

        app.inputs.set("register/confirm", "Secret123");
        submit_registration(&mut app, &event);
        assert!(app.screen == Screen::Register && app.popups().next().is_some(), "the login page waits until the user has read it");
    }

    #[test]
    fn a_login_without_password_goes_to_its_field() {
        let mut app = App::new(&Context::default());
        app.screen = Screen::Login;
        app.inputs.set("login/account", "");
        app.inputs.set("login/password", "");
        submit(&mut app, &Context::default());
        assert_eq!(app.inputs.wanted_focus(), Some("login/account"));
        app.inputs.set("login/account", "amy");
        submit(&mut app, &Context::default());
        assert_eq!(app.inputs.wanted_focus(), Some("login/password"));
        assert!(app.screen == Screen::Login);
    }
}
