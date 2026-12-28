//! Lists of what waits for an answer: friend applications and invitations to become a member.

use super::Popup;
use crate::{
    app::App,
    data::{Application, Invitation, time},
    dom::{El, div, image},
    i18n::{t, tf},
};

pub fn friends(app: &App) -> El {
    let applications = &app.store.friend_applications;
    list(
        applications.len(),
        |app| {
            if !app.store.friend_applications.is_empty() {
                app.open(Popup::confirm(t("confirm-reject-all-friend-application"), |app| {
                    let senders: Vec<_> = app.store.friend_applications.iter().map(|application| application.sender.id).collect();
                    app.store.reject_friends(&senders);
                }));
            }
        },
        applications.iter().map(application),
    )
}

pub fn invitations(app: &App) -> El {
    let invitations = &app.store.invitations;
    list(
        invitations.len(),
        |app| {
            if !app.store.invitations.is_empty() {
                app.open(Popup::confirm(t("confirm-reject-all-member-invitation"), |app| {
                    let servers: Vec<_> = app.store.invitations.iter().map(|invitation| invitation.server).collect();
                    app.store.answer_invitations(&servers, false);
                }));
            }
        },
        invitations.iter().map(|item| invitation(app, item)),
    )
}

fn list(count: usize, reject_all: fn(&mut App), items: impl Iterator<Item = El>) -> El {
    div("popup-wrapper").child(
        div("popup-body flex-col")
            .child(
                div("z-1 flex justify-between shrink-0 w-full p-[10px]")
                    .child(div("").text(format!("{}({count})", t("unprocessed"))))
                    .child(div("cursor-pointer hover:text-text-color-quaternary active:text-text-color-senary").text(t("reject-all")).click(move |app, _| reject_all(app))),
            )
            .child(div("flex flex-1 flex-col gap-[5px] items-center justify-start w-full min-h-0 p-[15px] overflow-y-scroll").children(items)),
    )
}

/// `side` is under the text on the right.
fn row(picture: El, name: &str, at: i64, request: &str, note: &str, side: El) -> El {
    let line = |text: String| div("text-text-color-quaternary break-all").text(text);
    div("flex justify-center shrink-0 w-full").child(picture).child(
        div("flex-1 min-w-0")
            .child(
                div("flex items-center justify-between")
                    .child(div("font-bold").text(name))
                    .child(div("text-text-color-quaternary").title(time::stamp(at)).text(time::ago(at))),
            )
            .child(
                div("flex flex-row items-start justify-between h-[80px] p-[2px] bg-background-secondary border border-border")
                    .child(div("col min-w-0 h-full overflow-y-auto").child(line(t(request))).child(line(format!("{}: {note}", t("note")))))
                    .child(side),
            ),
    )
}

fn answer(key: &str, act: impl FnOnce(&mut App) + 'static) -> El {
    div("flex items-center justify-center h-[23px] p-[3px] mb-[2px] bg-background border border-border hover:bg-hover active:bg-selected").text(t(key)).click(move |app, _| act(app))
}

fn application(application: &Application) -> El {
    let (id, name) = (application.sender.id, application.sender.name.clone());
    let picture = div("relative w-[40px] h-[40px] mr-[15px] shrink-0 cursor-pointer")
        .child(image(application.sender.avatar.clone(), "w-[40px] h-[40px]"))
        .click(move |app, _| app.open(Popup::UserInfo(id)));
    let answers = div("flex items-center justify-end min-w-max h-[28px] cursor-pointer")
        .child(answer("accept", move |app| app.open(Popup::ApproveFriend(id))))
        .child(answer("reject", move |app| {
            app.open(Popup::confirm(tf("confirm-reject-friend-application", &[&name]), move |app| app.store.reject_friends(&[id])));
        }));
    let chat = div("w-[30px] h-[28px] cursor-pointer")
        .child(div("w-full h-full bg-[url('/icon_notice_chat.png')] bg-position-[0_0] bg-auto hover:bg-position-[-30px_0] active:bg-position-[-60px_0]"))
        .click(move |app, _| app.message_to(id));
    let side = div("row self-end w-auto!").child(answers).child(chat);
    row(picture, &application.sender.name, application.at, "request-to-add-you-as-a-friend", &application.description, side)
}

fn invitation(app: &App, invitation: &Invitation) -> El {
    let id = invitation.server;
    let server = app.store.server_by_id(id);
    let picture = div("w-[45px] h-[45px] mr-[15px] shrink-0 cursor-pointer bg-[url('/im/SecretaryLogo.png')] bg-center bg-cover border border-border")
        .children(server.map(|server| image(server.avatar.clone(), "w-[43px] h-[43px]")));
    let answers = div("flex items-center justify-end min-w-max h-[28px] cursor-pointer")
        .child(answer("accept", move |app| app.store.answer_invitations(&[id], true)))
        .child(answer("reject", move |app| app.store.answer_invitations(&[id], false)));
    let name = server.map_or("", |server| server.name.as_str());
    row(picture, name, invitation.at, "invite-you-to-be-member", &invitation.description, div("row self-end w-auto!").child(answers))
}
