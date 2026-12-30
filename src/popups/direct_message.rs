//! A conversation with one user.

use super::Popup;
use crate::{
    app::{App, Window, close},
    data::{Id, Status, User},
    dom::{El, Event, div, image, textarea},
    i18n::t,
    text::rich,
    views::{
        self, channel,
        emoji::{self, Tools},
        menu::{self, Menu},
        messages,
        widgets::{badge_grid, level_icon},
    },
};

const MAX_LENGTH: usize = 1000;
/// The App lets the user shake the other window once in this many seconds.
const SHAKE_COOLDOWN: f64 = 3.0;

/// A line above the messages about the other user.
const INFO_ROW: &str = "flex shrink-0 items-start h-[25px] pt-[2px] pr-[5px] pl-[10px] frame-[im/serverin_bkg.png,7_100_10_fill]";

pub fn view(app: &App, window: &Window, id: Id) -> El {
    let Some(user) = app.store.user_by_id(id) else { return div("popup-wrapper") };
    let is_online_friend = app.store.is_friend(id) && user.status != Status::Offline;
    div("popup-wrapper").child(head(app, window, user)).child(
        div("relative flex flex-1 flex-col min-h-0")
            .child(div("absolute inset-x-0 -top-px h-[50px] bg-card-background frame-[im/jianbian_bkg.png,18_10_2_fill]"))
            .child(
                div("relative flex flex-1 min-h-0 frame-[im/normal_bkg.png,23_10_10_fill]")
                    .child(people(app, user, is_online_friend))
                    .child(div("shrink-0 w-px mt-[2px] bg-message-window-line"))
                    .child(
                        div("flex flex-1 flex-col min-w-0")
                            .children(notices(app, window, user, is_online_friend))
                            .child(conversation(app, window, id))
                            .child(tools(app, window, id))
                            .child(writing(app, window, id))
                            .child(div("shrink-0 h-[26px] bg-[url('/im/textad_bkg.png')] bg-size-[100%_100%]")),
                    ),
            ),
    )
}

fn head(app: &App, window: &Window, user: &User) -> El {
    let id = user.id;
    let is_friend = app.store.is_friend(id);
    let is_blocked = app.store.friend(id).is_some_and(|friend| friend.is_blocked);
    let tool = |picture: &'static str, key: &str| {
        div("tool-button px-0! bg-no-repeat bg-center").class(if is_friend { "w-[34px] h-[34px]" } else { "w-[32px] h-[32px]" }).bg_image(picture).title(t(key))
    };
    let missing = |picture, key| tool(picture, key).class("disabled opacity-50");
    let first = if is_friend { missing("im/Fileshare.png", "send-file") } else { tool("im/AddContact.png", "add-friend").click(move |app, _| app.open(Popup::ApplyFriend(id))) };
    let block = match (is_blocked, is_friend) {
        (true, _) => tool("im/UnblockUser.PNG", "unblock"),
        (false, true) => tool("im/BlockUser.png", "block"),
        (false, false) => tool("im/blacklist.png", "block"),
    };
    let address = format!("https://ricecall.com/report?type=user&id={}", app.store.name_of(id));
    let report = div("tool-button px-0! w-[32px] h-[32px] bg-[url('/im/report.png')] bg-no-repeat bg-center").title(t("report"));
    let buttons = div("flex gap-[5px]")
        .child(
            div("flex gap-[5px]")
                .class(if is_friend { "w-[115px]" } else { "w-[73px]" })
                .child(first)
                .child(block.click(move |app, _| app.open(Popup::block_user(app, id))))
                .when(is_friend, |el| el.child(missing("im/InviteTempGroup.png", "temporary-chat"))),
        )
        .child(report.click(move |_, event| views::open_url(&event.ctx, &address)));
    let window_button = |picture: &'static str, key: &str, act: fn(&mut App, &Event)| {
        div("shrink-0 w-[19px] h-[19px] cursor-pointer bg-no-repeat bg-position-[0_0] hover:bg-position-[-19px_0] active:bg-position-[-38px_0]").bg_image(picture).title(t(key)).click(act)
    };
    let (size_picture, size_key) = if window.is_maximized { ("im/icon_Restore.png", "restore") } else { ("im/icon_Maxsize.png", "maximize") };
    views::themed(div(
        "relative flex shrink-0 gap-[2px] items-start h-[90px] pt-[8px] pl-[10px] overflow-hidden text-title-color bg-main-color bg-no-repeat bg-position-[0_0] bg-cover",
    ))
    .window_drag()
    .child(div("shrink-0 w-[14px] h-[14px] mt-[6px] bg-[url('/im/chat.png')] bg-no-repeat"))
    .child(
        div("flex-1 min-w-0")
            .child(div("h-[23px] mr-[84px] truncate text-[14px] font-bold leading-[23px]").text(user.name.clone()))
            .child(div("h-[22px] mr-[10px] truncate leading-[22px]").text(user.signature.clone()))
            .child(buttons),
    )
    .child(
        div("absolute top-[6px] right-[7px] flex gap-[5px]")
            .child(window_button("im/icon_Minsize.png", "minimize", views::minimize))
            .child(window_button(size_picture, size_key, views::toggle_maximized))
            .child(window_button("im/icon_Close.png", "close", close)),
    )
}

fn people(app: &App, user: &User, is_online_friend: bool) -> El {
    let portrait = |user: &User| {
        let id = user.id;
        div("shrink-0 w-[120px] h-[120px] p-[10px] cursor-pointer bg-[url('/im/logoframe.png')] bg-no-repeat")
            .child(image(user.avatar.clone(), "w-[100px] h-[100px]"))
            .click(move |app, _| app.open(Popup::UserInfo(id)))
    };
    let badges = || [div("shrink-0 w-px h-[14px] mr-[5px] ml-[7px] bg-[url('/im/vsplitter.png')]"), badge_grid(user, 13)];
    div("flex shrink-0 flex-col justify-between w-[140px] pt-[10px] px-[10px] pb-[11px]")
        .child(
            div("flex flex-col gap-[5px]")
                .child(portrait(user).class_if(!is_online_friend, "grayscale"))
                .when(user.vip > 0, |el| el.child(div("vip-icon-big h-[16px] ml-[8px]").bg_image(format!("channel/icon_vip{}.gif", user.vip.min(5)))))
                .child(div("flex w-[120px] min-h-[65px] pl-[8px]").child(level_icon(user, false)).when(!user.badges.is_empty(), |el| el.children(badges()))),
        )
        .child(portrait(&app.store.user))
}

fn notices(app: &App, window: &Window, user: &User, is_online_friend: bool) -> Vec<El> {
    let friend = app.store.friend(user.id);
    let server = friend.filter(|_| is_online_friend).and_then(|friend| friend.server).and_then(|id| app.store.server_by_id(id));
    let mut rows = Vec::new();
    if let Some(server) = server {
        let id = server.id;
        rows.push(
            div(INFO_ROW)
                .class("gap-[7px]")
                .child(div("shrink-0 w-[12px] h-[12px] mt-[3px] bg-[url('/im/server_in.png')] bg-no-repeat"))
                .child(div("mr-[60px] min-w-0 truncate leading-[20px] cursor-pointer hover:underline").text(server.name.clone()).click(move |app, _| app.join_server(id))),
        );
    }
    if !is_online_friend && !window.is("notice-closed") {
        let text = t(if app.store.is_friend(user.id) { "non-online-message" } else { "non-friend-message" });
        let closing = div("shrink-0 w-[11px] h-[10px] mt-[2px] cursor-pointer bg-[url('/im/FileClose.png')] bg-no-repeat bg-position-[0_0] hover:bg-position-[-11px_0]");
        rows.push(
            div("flex shrink-0 gap-[5px] items-start min-h-[28px] pt-[10px] px-[5px] pb-[2px] text-text-color-secondary")
                .child(div("flex-1 min-w-0 leading-[16px]").text(text))
                .child(closing.title(t("close")).click(|app, _| app.win().set("notice-closed", 1))),
        );
    }
    if user.is_verified {
        rows.push(
            div(INFO_ROW)
                .class("gap-[5px]")
                .child(div("shrink-0 w-[17px] h-[16px] mt-px bg-[url('/official.png')] bg-no-repeat bg-center bg-cover"))
                .child(div("shrink-0 leading-[20px] text-text-color-quaternary").text(t("official-title")))
                .child(div("ml-[5px] min-w-0 truncate leading-[20px] text-text-official").text(t("is-official"))),
        );
    }
    rows
}

fn conversation(app: &App, window: &Window, id: Id) -> El {
    let conversation = app.store.direct_messages.iter().filter(|(with, _)| *with == id).map(|(_, message)| message);
    let list = div("flex flex-1 flex-col min-h-0 mt-[10px] ml-[5px] px-[5px] overflow-x-hidden overflow-y-scroll")
        .keep_at_end(messages::LIST)
        .menu(|app, event| {
            if let Some(copy) = menu::copy_selected(app, messages::LIST) {
                app.win().menu = Some(Menu::at_pointer(event, vec![copy]));
            }
        })
        .child(messages::view(conversation, false).class("shrink-0"))
        .child(div("shrink-0 min-h-[10px]"));
    let unread = window.unread.view(|app, _| {
        app.win().unread.forget();
        app.win().dom.go_to_end(messages::LIST);
    });
    div("relative flex flex-1 flex-col min-h-0").child(list).children(unread.map(|el| el.class("top-[10px]")))
}

fn tools(app: &App, window: &Window, id: Id) -> El {
    let button = |icon: &'static str| div("message-tool-button before:w-[18px] before:h-[18px]").class(icon);
    let can_shake = app.store.is_friend(id) && app.now >= window.get("shake-again") as f64;
    div("flex shrink-0 gap-[5px] h-[26px] pt-[2px] pr-[10px] pl-[8px] frame-[im/font-bar.png,1_2_1_300_fill]")
        .child(button("before:bg-[url('/FontButton.png')] disabled").title(t("font")))
        .child(emoji::opens(button("before:bg-[url('/FaceButton.png')]"), true, Tools::Font, window.key("message")))
        .child(button("before:bg-[url('/ScreenShot.png')]").click(|app, _| {
            let key = app.win().key("message");
            super::image_cropper::choose_for_text(app, &key);
        }))
        .child(button("before:w-[16px]! before:h-[16px]! before:bg-[url('/im/Nudge.png')]").class_if(!can_shake, "disabled").click(move |app, _| {
            let again = app.now + SHAKE_COOLDOWN;
            app.win().set("shake-again", again.ceil() as i64);
            app.store.shake(id);
            if !app.store.is_live() {
                app.shake(id);
            }
        }))
        .child(
            div("message-tool-button gap-[5px] w-auto h-[24px] px-[4px] ml-auto text-text-toolbar hover:text-text-color-secondary")
                .child(div("shrink-0 w-[18px] h-[18px] bg-[url('/im/history.png')]"))
                .child(div("").text(t("message-history")))
                .click(move |app, _| app.open(Popup::ChatHistory(id))),
        )
}

fn writing(app: &App, window: &Window, id: Id) -> El {
    let key = window.key("message");
    let is_too_long = rich::length(app.inputs.get(&key)) > MAX_LENGTH;
    let can_send = !is_too_long && !app.inputs.rich(&key).is_empty();
    let send = move |app: &mut App, _: &Event| {
        let key = app.win().key("message");
        if can_send {
            let text = rich::to_html(&app.inputs.rich(&key));
            app.store.send_direct_message(id, &text);
            app.inputs.set(key.clone(), "");
        }
        app.inputs.focus(&key);
    };
    div("flex shrink-0 gap-[5px] h-[91px] py-[3px] pr-[10px] frame-[im/input_bkg.png,10_fill]")
        .child(textarea(key, "flex-1 min-w-0 px-[8px] py-[5px] leading-[1.5] break-all").styled().class_if(is_too_long, "border border-text-warning").enter(send))
        .child(channel::send_button(can_send).class("self-center mr-[-2px]").click(send))
}
