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
    let head = div("flex shrink-0 items-center justify-between h-[33px] mx-[9px] pt-[3px] pr-[2px] pl-[5px] pb-[4px] text-text-color-quaternary border-b border-b-request-line")
        .child(div("").text(format!("{}({count})", t("unprocessed"))))
        .child(div("cursor-pointer hover:underline").text(t("reject-all")).click(move |app, _| reject_all(app)));
    div("popup-wrapper bg-request-background").child(head).child(div("flex-1 min-h-0 overflow-y-auto [scrollbar-gutter:stable]").children(items))
}

/// One request: who it comes from, when, what it says, and the buttons to answer it.
struct Request<'a> {
    picture: El,
    name: &'a str,
    /// Only people have an account to show behind their name.
    account: Option<&'a str>,
    at: i64,
    content: &'static str,
    note_title: &'static str,
    note: &'a str,
}

impl Request<'_> {
    fn view(self, accept: impl FnOnce(&mut App) + 'static, reject: impl FnOnce(&mut App) + 'static, more: Option<El>) -> El {
        let head = div("flex gap-[7px] items-center h-[18px] mb-[5px] text-text-color-secondary")
            .child(div("min-w-0 truncate").text(self.name))
            .when_some(self.account, |el, account| el.child(div("shrink-0").text(format!("(@{account})"))))
            .child(div("shrink-0 ml-auto text-request-time").title(time::stamp(self.at)).text(time::ago(self.at)));
        let options = div("request-options")
            .child(div("request-button left").text(t("accept")).click(move |app, _| accept(app)))
            .child(div("request-button right").text(t("reject")).click(move |app, _| reject(app)))
            .children(more);
        div("request-item").child(self.picture).child(
            div("flex-1 min-w-0").child(head).child(
                div("relative px-[8px] pt-[8px] pb-[24px] leading-[17px] text-text-color-quaternary wrap-anywhere bg-request-box border border-request-box-border rounded-[1px]")
                    .child(div("").text(t(self.content)))
                    .child(div("").text(format!("{}: {}", t(self.note_title), self.note)))
                    .child(options),
            ),
        )
    }
}

fn picture(avatar: &str) -> El {
    div("shrink-0 w-[30px] h-[30px] mt-[2px] p-px border border-request-avatar-border").child(image(avatar, "w-[26px] h-[26px]"))
}

fn application(application: &Application) -> El {
    let sender = &application.sender;
    let (id, name) = (sender.id, sender.name.clone());
    let chat = div("w-[30px] h-[28px] cursor-pointer bg-[url('/icon_notice_chat.png')] bg-position-[0_0] hover:bg-position-[-30px_0] active:bg-position-[-60px_0]");
    Request {
        picture: picture(&sender.avatar).class("cursor-pointer").click(move |app, _| app.open(Popup::UserInfo(id))),
        name: &sender.name,
        account: Some(&sender.display_id),
        at: application.at,
        content: "request-to-add-you-as-a-friend",
        note_title: "note",
        note: &application.description,
    }
    .view(
        move |app| app.open(Popup::ApproveFriend(id)),
        move |app| app.open(Popup::confirm(tf("confirm-reject-friend-application", &[&name]), move |app| app.store.reject_friends(&[id]))),
        Some(chat.click(move |app, _| app.message_to(id))),
    )
}

fn invitation(app: &App, invitation: &Invitation) -> El {
    let id = invitation.server;
    let server = app.store.server_by_id(id);
    Request {
        picture: picture(server.map_or("default/serverAvatar.webp", |server| &server.avatar)),
        name: server.map_or("", |server| &server.name),
        account: None,
        at: invitation.at,
        content: "invite-you-to-be-member",
        note_title: "member-invitation-description",
        note: &invitation.description,
    }
    .view(move |app| app.store.answer_invitations(&[id], true), move |app| app.store.answer_invitations(&[id], false), None)
}
