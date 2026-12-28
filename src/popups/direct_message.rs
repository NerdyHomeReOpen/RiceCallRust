//! A conversation with one user.

use super::Popup;
use crate::{
    app::{App, Window},
    data::{Id, Status},
    dom::{El, div, image, textarea},
    i18n::t,
    text::rich,
    views::{
        self,
        emoji::{self, Tools}, messages,
        widgets::{badge_grid, level_icon},
    },
};

const MAX_LENGTH: usize = 3000;
/// The App lets the user shake the other window once in this many seconds.
const SHAKE_COOLDOWN: f64 = 3.0;

pub fn view(app: &App, window: &Window, id: Id) -> El {
    let Some(user) = app.store.user_by_id(id) else { return div("popup-wrapper") };
    let is_friend = app.store.is_friend(id);
    let is_blocked = app.store.friend(id).is_some_and(|friend| friend.is_blocked);
    let is_offline = user.status == Status::Offline;
    let is_online_friend = is_friend && !is_offline;
    let server = app.store.friend(id).and_then(|friend| friend.server).and_then(|id| app.store.server_by_id(id));

    let tool = |classes: &'static str| div("min-w-[30px] min-h-[30px] cursor-pointer bg-no-repeat bg-center bg-contain").class(classes);
    let head = views::themed(div("flex flex-col shrink-0 items-start w-full px-[10px] pb-[5px] text-secondary-color bg-main-color bg-no-repeat bg-position-[0_-30px] bg-cover"))
        .child(div("min-h-[20px] ml-[18px]").text(user.signature.clone()))
        .child(
            div("flex gap-[5px] ml-[18px]")
                .child(if !is_friend {
                    tool("bg-[url('/im/AddContact.png')]").click(move |app, _| app.open(Popup::ApplyFriend(id)))
                } else {
                    tool(if is_blocked { "bg-[url('/im/UnblockUser.PNG')]" } else { "bg-[url('/im/BlockUser.png')]" }).click(move |app, _| app.open(Popup::block_user(app, id)))
                })
                .child(tool("bg-[url('/im/report.png')]").click(|_, event| views::open_url(&event.ctx, "https://ricecall.com/report?type=user"))),
        );

    let portrait = |avatar: &str, id: Id| {
        div("relative w-[100px] h-[100px] m-[10px] cursor-pointer")
            .child(image(avatar.to_owned(), "w-[100px] h-[100px]"))
            .child(div("absolute -top-[10px] -left-[10px] z-1 w-[120px] h-[120px] bg-[url('/im/logoframe.png')] bg-no-repeat bg-center bg-cover"))
            .click(move |app, _| app.open(Popup::UserInfo(id)))
    };
    let people = div("flex flex-col shrink-0 items-center justify-between w-fit h-full p-[10px] border-r border-border")
        .child(
            div("flex flex-col gap-[5px]")
                .child(portrait(&user.avatar, id).class_if(!is_online_friend, "grayscale"))
                .when(user.vip > 0, |el| el.child(div("vip-icon-big").bg_image(format!("channel/icon_vip{}.gif", user.vip.min(5)))))
                .child(
                    div("flex flex-nowrap w-[120px]")
                        .child(level_icon(user, false))
                        .when(!user.badges.is_empty(), |el| el.child(div("w-[2px] h-[15px] mx-[10px] shrink-0 bg-[url('/mf_spliter.png')] bg-cover")))
                        .child(badge_grid(user, 13)),
                ),
        )
        .child(portrait(&app.store.user.avatar, app.store.user.id));

    let bar = || {
        div("relative flex items-center w-full h-[22px]")
            .child(div("absolute -bottom-px left-0 w-full h-[22px] bg-[url('/im/serverin_bkg.png')] bg-no-repeat bg-center bg-contain"))
    };
    let notices = div("relative shrink-0")
        .when(is_online_friend, |el| {
            el.children(server.map(|server| {
                let id = server.id;
                bar()
                    .class("group cursor-pointer")
                    .child(div("min-w-[14px] min-h-[14px] ml-[10px] bg-no-repeat bg-position-[0_0] bg-contain bg-[url('/im/server_in.png')]"))
                    .child(div("w-full ml-[5px] group-hover:underline").text(server.name.clone()))
                    .click(move |app, _| app.join_server(id))
            }))
        })
        .when(!is_online_friend, |el| el.child(bar().child(div("w-full ml-[5px]").text(t(if is_friend { "non-online-message" } else { "non-friend-message" })))))
        .when(user.is_verified, |el| {
            el.child(
                bar()
                    .child(div("w-[17px] h-[16px] ml-[10px] bg-[url('/official.png')] bg-no-repeat bg-center bg-cover"))
                    .child(div("ml-[5px] text-text-color-quaternary").text(t("official-title")))
                    .child(div("ml-[10px] text-text-official").text(t("is-official"))),
            )
        });

    let is_resting = app.now < window.get("shake-again") as f64;
    let button = |classes: &'static str| div("min-w-[18px] min-h-[18px] mr-[10px] cursor-pointer bg-position-[0_0]").class(classes);
    let toolbar = div("flex justify-between shrink-0 w-full min-h-[30px] bg-[url('/tool_bkg.svg')] bg-no-repeat bg-position-[0_0] bg-cover border-y border-border")
        .child(
            div("flex items-center ml-[5px]")
                .child(button("bg-[url('/FaceButton.png')]").click(|app, event| {
                    let picker = emoji::Picker::new(Tools::Font, app.win().key("message"));
                    app.win().menu = Some(views::menu::Menu::emoji(event, true, picker));
                }))
                .child(button("bg-[url('/ScreenShot.png')]").click(|app, _| {
                    let key = app.win().key("message");
                    super::image_cropper::choose_for_text(app, &key);
                }))
                .child(button("bg-[url('/im/Nudge.png')]").class_if(!is_friend || is_resting, "disabled").click(move |app, _| {
                    let again = app.now + SHAKE_COOLDOWN;
                    app.win().set("shake-again", again.ceil() as i64);
                    app.store.shake(id);
                    if !app.store.is_live() {
                        app.shake(id);
                    }
                })),
        )
        .child(
            div("flex items-center ml-[5px]").child(
                div("flex items-center h-full mr-[15px] cursor-pointer")
                    .child(div("min-w-[18px] min-h-[18px] mr-[3px] bg-[url('/im/history.png')] bg-no-repeat bg-position-[0_0] bg-contain"))
                    .text(t("message-history"))
                    .click(move |app, _| app.open(Popup::ChatHistory(id))),
            ),
        );

    let key = window.key("message");
    let is_too_long = rich::length(app.inputs.get(&key)) > MAX_LENGTH;
    let conversation = app.store.direct_messages.iter().filter(|(with, _)| *with == id).map(|(_, message)| message);
    div("popup-wrapper").child(head).child(
        div("popup-body").child(people).child(
            div("flex flex-1 flex-col min-w-0 min-h-0")
                .child(notices)
                .child(
                    div("flex flex-1 flex-col min-h-0 pt-[10px] px-[10px] overflow-x-hidden overflow-y-scroll")
                        .stick_to_bottom()
                        .child(messages::view(conversation, false).class("shrink-0"))
                        .child(div("min-h-[10px]")),
                )
                .child(
                    div("flex flex-col shrink-0 w-full h-[150px] overflow-hidden").child(toolbar).child(
                        textarea(key, "flex-1 w-full p-[8px] leading-[1.5] break-all").styled().class_if(is_too_long, "border border-text-warning").enter(move |app, _| {
                            let key = app.win().key("message");
                            let chars = app.inputs.rich(&key);
                            if !is_too_long && !chars.is_empty() {
                                app.store.send_direct_message(id, &rich::to_html(&chars));
                                app.inputs.set(key, "");
                            }
                        }),
                    ),
                ),
        ),
    )
}
