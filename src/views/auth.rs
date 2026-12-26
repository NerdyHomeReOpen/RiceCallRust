//! Login, registration and the choice between the official and the test service.

use crate::{
    app::{App, Screen, Window},
    dom::{El, div, input, txt},
    i18n::{t, tf},
    popups::{DialogKind, Popup},
    views::widgets::{checkbox, title_button},
};

const BUTTON: &str = "flex items-center justify-center w-[200px] h-[42px] mt-[10px] text-text-inverse cursor-pointer bg-button-auth rounded-[4px] \
                      hover:bg-button-auth-hover active:bg-button-auth";
const BUTTON_DISABLED: &str = "flex items-center justify-center w-[200px] h-[42px] mt-[10px] text-text-inverse cursor-not-allowed bg-button-auth rounded-[4px] opacity-60";
const LINK: &str = "flex items-end cursor-pointer hover:text-main-color";
const LOGO: &str = "block min-w-[226px] min-h-[54px] bg-[url('/login_logo.svg')] bg-no-repeat bg-center bg-contain";

pub fn view(app: &App, window: &Window) -> El {
    div("flex flex-col w-full h-full bg-background overflow-hidden").child(header()).child(match app.screen {
        Screen::Register => register(app, window),
        Screen::ChangeEnvironment => change_environment(),
        screen => login(app, window, screen == Screen::LoggingIn),
    })
}

fn header() -> El {
    super::title_bar("min-h-[40px]")
        .child(
            div("flex flex-row gap-[5px] items-center justify-between px-[10px]")
                .child(div("min-w-[18px] min-h-[18px] bg-[url('/rc_logo_small.svg')] bg-no-repeat bg-center"))
                .child(div("min-w-[60px] min-h-[24px] bg-[url('/login_logo_title.svg')] bg-no-repeat bg-center bg-contain")),
        )
        .child(
            div("flex gap-[5px] items-center justify-end min-w-fit mr-[10px]")
                .child(title_button(super::MINIMIZE, super::minimize))
                .child(title_button(super::CLOSE, super::close_window)),
        )
}

fn login(app: &App, window: &Window, is_loading: bool) -> El {
    let account = app.inputs.get("login/account");
    let can_submit = !account.is_empty() && !app.inputs.get("login/password").is_empty();
    let form = div("flex flex-col gap-[10px] items-center justify-center w-full h-[60%]");
    let form = if is_loading {
        form.child(div("text-[12px] text-text-color-secondary").text(format!("{}...", t("logining"))))
            .child(div("flex items-center justify-center w-[256px] h-[12px] bg-[url('/icon_loading.gif')] bg-no-repeat bg-center"))
    } else {
        form.child(
            div("flex flex-col w-full max-w-[400px]")
                .child(div("mb-[5px] text-text-color-secondary text-left").text(t("account")))
                .child(account_field(app, window)),
        )
        .child(
            div("flex flex-col w-full max-w-[400px]")
                .child(div("mb-[5px] text-text-color-secondary text-left").text(t("password")))
                .child(
                    div("group relative flex border border-border shadow-input-inset hover:border-border-secondary").child(
                        input("login/password", "relative flex-1 h-[29px] p-[8px]").placeholder(t("please-input-password")).password().enter(|app, event| submit(app, &event.ctx)),
                    ),
                ),
        )
        .child(
            div("flex items-center justify-between w-full max-w-[400px] text-[12px] text-text-color-quaternary")
                .child(div("flex items-center").child(checkbox(window.is("remember"), |app, _| {
                    let window = app.win();
                    window.toggle("remember");
                    // Automatic login needs a remembered account.
                    if !window.is("remember") {
                        window.set("auto-login", 0);
                    }
                })).text(t("remember-account")))
                .child(div("flex items-center").child(checkbox(window.is("auto-login"), |app, _| {
                    let window = app.win();
                    window.toggle("auto-login");
                    if window.is("auto-login") {
                        window.set("remember", 1);
                    }
                })).text(t("auto-login"))),
        )
        .child(if can_submit { div(BUTTON).text(t("login")).click(|app, event| submit(app, &event.ctx)) } else { div(BUTTON_DISABLED).text(t("login")) })
    };
    div("flex flex-1 flex-col items-center justify-center min-w-0 min-h-0 bg-background")
        .child(div("flex flex-col gap-[10px] items-center justify-center w-[226px] h-full").child(div(LOGO)).child(form))
        .child(
            div("flex items-center justify-between w-full px-[15px] py-[10px] text-[12px] text-text-color-quaternary bg-footer-background border-t border-t-border")
                .child(
                    div("flex gap-[10px] items-center")
                        .child(
                            div(LINK)
                                .child(div("min-w-[14px] min-h-[14px] mr-[5px] bg-cover bg-[url('/icon_createaccount.svg')] bg-no-repeat"))
                                .text(t("register-account"))
                                .click(|app, _| app.screen = Screen::Register),
                        )
                        .child(txt("/"))
                        .child(div(LINK).text(t("change-server")).click(|app, _| app.screen = Screen::ChangeEnvironment)),
                )
                .child(
                    div(LINK)
                        .child(div("min-w-[14px] min-h-[14px] mr-[5px] bg-cover bg-[url('/icon_getpass.svg')] bg-no-repeat"))
                        .text(t("forgot-password")),
                ),
        )
}

fn account_field(app: &App, window: &Window) -> El {
    let list = div("absolute top-[30px] left-0 z-1 flex flex-col w-full h-[200px] overflow-y-auto bg-background border border-border").children(app.store.accounts.iter().map(|account| {
        let (chosen, deleted) = (account.clone(), account.clone());
        div("relative flex shrink-0 items-center justify-between w-full h-[25px] px-[3px] hover:bg-hover")
            .text(account.clone())
            .child(
                div("min-w-[18px] min-h-[18px] cursor-pointer bg-[url('/loading_close.svg')] bg-[position:0_0] bg-cover hover:bg-[position:-18px_0] active:bg-[position:-36px_0]")
                    .click(move |app, _| app.store.accounts.retain(|account| *account != deleted)),
            )
            .click(move |app, _| {
                app.inputs.set("login/account", chosen);
                app.inputs.set("login/password", if app.address.is_some() { "" } else { "password" });
                app.win().set("accounts", 0);
            })
    }));
    div("group relative flex border border-border shadow-input-inset hover:border-border-secondary")
        .child(input("login/account", "relative flex-1 h-[29px] p-[8px]").placeholder(t("please-input-account")))
        .child(
            div("group relative flex items-center justify-center w-[25px] h-[29px] group-hover:gradient-select active:gradient-select-active")
                .child(div("w-[2px] h-[20px] mr-[3px] bg-[url('/channel/icon_v_split.svg')] bg-no-repeat"))
                .child(div("w-[20px] h-[12px] bg-[url('/login_combobox_triangle.svg')] bg-no-repeat bg-[position:-7px_0] group-hover:bg-[position:-33px_0] group-active:bg-[position:-59px_0]"))
                .click(|app, _| app.win().toggle("accounts")),
        )
        .when(window.is("accounts"), |el| el.child(list))
        .outside(|app, _| app.win().set("accounts", 0))
}

/// Shows the waiting screen for a moment, then the main window; no account is checked.
fn submit(app: &mut App, ctx: &eframe::egui::Context) {
    if app.inputs.get("login/account").is_empty() || app.inputs.get("login/password").is_empty() {
        return;
    }
    if app.address.is_some() {
        return app.log_in(ctx);
    }
    app.screen = Screen::LoggingIn;
    app.login_done_at = ctx.input(|i| i.time) + 1.2;
}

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
    let can_submit = FIELDS.iter().all(|field| problem(app, field.name).is_none());
    let form = div("flex flex-col gap-[10px] items-center justify-center w-[300px]")
        .children(FIELDS.iter().map(|field| {
            // A field is only checked once something was typed into it.
            let error = if window.is(field.name) { problem(app, field.name) } else { None };
            let name = field.name;
            let text = input(name, "relative flex-1 h-[29px] p-[8px] bg-background border border-border shadow-input-inset hover:border-border-secondary")
                .class_if(error.is_some(), "border-text-warning hover:border-text-warning")
                .placeholder(t(field.placeholder))
                .change(move |app, _| app.win().set(name, 1));
            div("flex flex-col gap-[3px] w-full")
                .child(
                    div("flex items-center w-full")
                        .child(div("w-[80px] pr-[10px] text-[12px] text-text-color-secondary text-right").text(t(field.label)))
                        .child(if field.is_password { text.password() } else { text }),
                )
                .child(match error {
                    Some(error) => div("ml-[80px] text-text-warning").text(t(error)),
                    None => div("ml-[80px] text-text-color-quaternary").text(t(field.hint)),
                })
        }))
        .child(if can_submit {
            div(BUTTON).text(t("register")).click(|app, event| {
                if app.address.is_some() {
                    return app.register(&event.ctx);
                }
                app.screen = Screen::Login;
                let text = tf("message:register-success", &[app.inputs.get("register/email")]);
                app.open(Popup::dialog(DialogKind::Success, text));
            })
        } else {
            div(BUTTON_DISABLED).text(t("register"))
        });
    div("flex flex-1 flex-col items-center justify-center bg-background-secondary")
        .child(div("flex flex-1 flex-col items-center justify-center w-full h-[60%]").child(form))
        .child(back_to_login())
}

fn back_to_login() -> El {
    div("flex items-center justify-start w-full px-[15px] py-[10px] mt-auto text-[12px] text-text-color-quaternary bg-footer-background border-t border-t-border").child(
        div(LINK).child(div("min-w-[14px] min-h-[14px] mr-[5px]")).text(t("back-to-login")).click(|app, _| app.screen = Screen::Login),
    )
}

fn change_environment() -> El {
    div("flex flex-1 flex-col items-center justify-center bg-background-secondary")
        .child(
            div("flex flex-col gap-[10px] items-center justify-center w-[226px] h-full").child(div(LOGO)).child(
                div("flex flex-col gap-[10px] items-center w-full max-w-[400px]")
                    .child(div(BUTTON).text(t("prod-server")).click(|app, _| app.screen = Screen::Login))
                    .child(div(BUTTON).text(t("test-server")).click(|app, _| {
                        app.open(Popup::confirm(t("confirm-change-server-to-dev"), |app| app.screen = Screen::Login));
                    })),
            ),
        )
        .child(back_to_login())
}
