//! The small popups: a question, a few fields and buttons.

use super::{DialogKind, Popup, button, button_if, dialog_icon, wrapper};
use crate::{
    app::{App, Window, close},
    data::{Friend, Id, Relation, Server, time},
    dom::{El, Event, Run, div, image, input, rich, select, textarea},
    i18n::{t, tf},
    views::{
        MESSAGE_LOOK, WEBSITE, markdown,
        widgets::{checkbox, radio, vip_icon},
    },
};

/// The most characters of the text with an application or an invitation.
const NOTE_MAX: usize = 200;

/// The texts the fields start with.
pub fn prepare(popup: &Popup, app: &mut App, window: &mut Window) {
    let store = &app.store;
    let text = match popup {
        Popup::ChannelPassword(_) => return app.inputs.focus(&window.key("text")),
        Popup::DirectMessage(_) => return app.inputs.set_rich(window.key("message"), &[], Some(MESSAGE_LOOK)),
        Popup::EditChannelName(id) => store.channel_by_id(*id).map(|channel| channel.name.clone()).unwrap_or_default(),
        Popup::EditFriendGroupName(id) => store.friend_groups.iter().find(|group| group.id == *id).map(|group| group.name.clone()).unwrap_or_default(),
        Popup::EditFriendNote(id) => store.friend(*id).map(|friend| friend.note.clone()).unwrap_or_default(),
        Popup::EditNickname(id) => store.member_of(app.here(), *id).and_then(|member| member.nickname.clone()).unwrap_or_default(),
        Popup::ApplyFriend(id) => store.asked.get(id).cloned().unwrap_or_default(),
        Popup::ApplyMember(id) => store.applied.get(id).cloned().unwrap_or_default(),
        Popup::InviteMember(id) => store.invited.get(&(app.here(), *id)).cloned().unwrap_or_default(),
        Popup::MemberApplicationSetting(id) => store.server_by_id(*id).map(|server| server.apply_notice.clone()).unwrap_or_default(),
        _ => return,
    };
    app.inputs.set(window.key("text"), text);
}

pub fn view(popup: &Popup, app: &App, window: &Window) -> Option<El> {
    Some(match popup {
        Popup::AppUpdate(state) => app_update(*state),
        Popup::ApplyFriend(id) => apply_friend(app, window, *id),
        Popup::ApplyMember(id) => apply_member(app, window, *id),
        Popup::ApproveFriend(id) => approve_friend(app, window, *id),
        Popup::BlockMember(id) => block_member(app, *id),
        Popup::ChannelPassword(id) => channel_password(app, window, *id),
        Popup::CreateChannel(parent) => create_channel(app, window, *parent),
        Popup::CreateFriendGroup => friend_group_name(app, window, |app, name| app.store.create_friend_group(name)),
        Popup::EditChannelName(id) => edit_channel_name(app, window, *id),
        Popup::EditFriendGroupName(id) => {
            let id = *id;
            friend_group_name(app, window, move |app, name| app.store.rename_friend_group(id, name))
        }
        Popup::EditFriendNote(id) => edit_friend_note(app, window, *id),
        Popup::EditNickname(id) => edit_nickname(app, window, *id),
        Popup::InviteFriend(id) => invite_friend(app, window, *id),
        Popup::InviteMember(id) => invite_member(app, window, *id),
        Popup::KickFromChannel(id) => kick(app, window, *id, false),
        Popup::KickFromServer(id) => kick(app, window, *id, true),
        Popup::MemberApplicationSetting(id) => member_application_setting(app, window, *id),
        Popup::MembersOnlyServer(id) => members_only_server(*id),
        Popup::RtcDisconnect(count) => rtc_disconnect(*count),
        Popup::SearchUser => search_user(app, window),
        Popup::ServerAnnouncement => server_announcement(app),
        Popup::ServerApp => server_app(app),
        Popup::ServerBroadcast(id) => server_broadcast(app, window, *id),
        _ => return None,
    })
}

fn label(text: impl Into<String>) -> El {
    div("label").text(text)
}

fn hint(text: impl Into<String>) -> El {
    label(text).class("text-text-popup-hint")
}

fn text_of(app: &App, window: &Window, name: &str) -> String {
    app.inputs.get(&window.key(name)).trim().to_owned()
}

/// The one text of the popup.
fn field(window: &Window, max: usize) -> El {
    input(window.key("text"), "field").max_len(max)
}

/// What the program does before it starts, when there is a newer version.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Update {
    Checking,
    /// How many percent are here.
    Downloading(u32),
    Installing,
    Failed { is_major: bool },
}

/// The version in the pictures of the App; this program does not look for updates.
const NEXT_VERSION: &str = "0.6.0";

fn app_update(state: Update) -> El {
    let word = |key: &str| t(key).replace("{{version}}", NEXT_VERSION).replace("{{url}}", WEBSITE);
    if let Update::Failed { is_major } = state {
        let text = markdown::view(&word(if is_major { "app-update-failed-major" } else { "app-update-failed-minor" }));
        let body = div("dialog-content max-h-full overflow-y-auto").child(dialog_icon(DialogKind::Warning)).child(div("dialog-message min-w-0").child(text));
        let website = button("app-update-open-website", |_, event| event.ctx.open_url(eframe::egui::OpenUrl::new_tab(WEBSITE)));
        return wrapper("", body, vec![website, button(if is_major { "close" } else { "app-update-continue" }, close)]);
    }
    let (text, percent) = match state {
        Update::Downloading(percent) => (word("app-update-downloading").replace("{{percent}}", &percent.to_string()), Some(percent)),
        Update::Installing => (word("app-update-installing"), None),
        _ => (word("app-update-checking"), None),
    };
    let bar = |percent: u32| div("w-full h-[8px] bg-hover rounded-[4px] overflow-hidden").child(div("h-full bg-text-link rounded-l-[4px]").w_share(percent as f32 / 100.0));
    let body = div("dialog-content flex-col justify-center gap-[12px]").child(div("dialog-message").text(text)).children(percent.map(bar));
    div("popup-wrapper").child(div("popup-body").child(body))
}

fn rtc_disconnect(count: u32) -> El {
    let text = markdown::view(&tf("rtc-disconnect-message", &[&count.to_string()]));
    let body = div("dialog-content max-h-full overflow-y-auto").child(dialog_icon(DialogKind::Info)).child(div("dialog-message min-w-0").child(text));
    wrapper("", body, vec![button("confirm", close)])
}

/// Why a guest cannot come in, with the way to become a member.
fn members_only_server(id: Id) -> El {
    let apply = Run::link(t("members-only-server-apply.link"), "text-text-link underline hover:text-text-link-hover", move |app, _| {
        app.close();
        app.open(Popup::ApplyMember(id));
    });
    let line = vec![Run::text(format!("{} ", t("members-only-server-apply.prefix")), ""), apply, Run::text(t("members-only-server-apply.suffix"), "")];
    let text = div("flex-1 min-w-0 leading-[17px]").child(div("").text(t("members-only-server-description"))).child(rich(line, ""));
    let icon = div("dialog-icon").bg_image("pic_alert2.png");
    wrapper("", div("dialog-content").child(icon).child(text), vec![button("close", close)])
}

fn channel_password(app: &App, window: &Window, id: Id) -> El {
    let name = app.store.channel_by_id(id).map(crate::views::channel_name).unwrap_or_default();
    let enter = move |app: &mut App, _: &Event| {
        let key = app.win().key("text");
        let password = app.inputs.get(&key).to_owned();
        app.close();
        app.store.enter_channel(id, Some(&password));
    };
    wrapper(
        "small h-[35px] pr-[8px] pb-0",
        div("dialog-form gap-[13px] px-[24px]")
            .child(label(t("please-enter-password-to-join")).class("flex items-center min-h-[30px] py-0 leading-[15px]"))
            .child(
                div("grid grid-cols-[fit-content(124px)_1fr] gap-y-[8px] items-center ml-[51px]")
                    .child(label(t("channel-name")).class("min-w-[62px]"))
                    .child(label(name).class("w-auto truncate"))
                    .child(label(t("please-enter-the-channel-password")).class("min-w-[62px]"))
                    .child(field(window, 4).class("w-[150px] h-[22px]").enter(enter)),
            ),
        vec![button("confirm", enter), button("cancel", close)],
    )
}

fn create_channel(app: &App, window: &Window, parent: Option<Id>) -> El {
    let name = text_of(app, window, "text");
    let parent_name = parent.and_then(|id| app.store.channel_by_id(id)).map_or_else(|| t("none"), crate::views::channel_name);
    wrapper(
        "small",
        div("dialog-rows justify-start").child(label(t("parent-channel"))).child(label(parent_name)).child(label(t("channel-name"))).child(field(window, 32)),
        vec![
            button_if(!name.is_empty(), "confirm", move |app, _| {
                app.close();
                app.store.create_channel(name, parent);
            }),
            button("cancel", close),
        ],
    )
}

/// One text with its name over it.
fn friend_group_name(app: &App, window: &Window, submit: impl FnOnce(&mut App, String) + 'static) -> El {
    let name = text_of(app, window, "text");
    let confirm = button_if(!name.is_empty(), "confirm", move |app, _| {
        app.close();
        submit(app, name);
    });
    wrapper(
        "large",
        div("dialog-form gap-0 px-[20px]").child(label(t("please-input-friend-group-name"))).child(field(window, 32)),
        vec![confirm, button("cancel", close)],
    )
}

fn edit_channel_name(app: &App, window: &Window, id: Id) -> El {
    let name = text_of(app, window, "text");
    let confirm = button_if(!name.is_empty(), "confirm", move |app, _| {
        app.close();
        app.store.change_channel(id, |channel| channel.name = name);
    });
    wrapper("small", div("dialog-rows gap-x-[5px]").child(label(t("channel-name-label"))).child(field(window, 32)), vec![confirm, button("cancel", close)])
}

fn edit_friend_note(app: &App, window: &Window, id: Id) -> El {
    let note = text_of(app, window, "text");
    let name = app.store.friend(id).map(|friend| friend.user.name.clone()).unwrap_or_default();
    wrapper(
        "large",
        div("dialog-form").child(label(t("friend-note-name"))).child(input(window.key("text"), "field").placeholder(name)),
        vec![
            button("confirm", move |app, _| {
                app.close();
                app.store.note_friend(id, note);
            }),
            button("cancel", close),
        ],
    )
}

fn edit_nickname(app: &App, window: &Window, id: Id) -> El {
    let server = app.here();
    let name = app.store.member_of(server, id).map(|member| member.user.name.clone()).unwrap_or_default();
    let nickname = Some(text_of(app, window, "text")).filter(|nickname| !nickname.is_empty());
    let apply = {
        let nickname = nickname.clone();
        move |app: &mut App| app.store.set_nickname(server, id, nickname)
    };
    let submit = apply.clone();
    let question = if id == app.store.user.id { "please-enter-your-nickname" } else { "please-enter-the-member-nickname" };
    wrapper(
        "small",
        div("dialog-form px-[15px]")
            .child(div("flex").child(label(format!("{}:", t("nickname")))).child(hint(name).class("shrink min-w-0")))
            .child(label(t(question)))
            .child(field(window, 32)),
        vec![
            button("confirm", move |app, _| {
                app.close();
                submit(app);
            }),
            button("cancel", close),
            button("apply", move |app, _| apply(app)),
        ],
    )
}

fn search_user(app: &App, window: &Window) -> El {
    let error = match window.get("error") {
        1 => Some("user-not-found"),
        2 => Some("user-is-friend"),
        3 => Some("cannot-add-yourself"),
        _ => None,
    };
    let search = |app: &mut App, _: &Event| {
        let key = app.win().key("text");
        let query = app.inputs.get(&key).trim().to_owned();
        if query.is_empty() {
            return;
        }
        if app.store.is_live() {
            return app.search_user(query);
        }
        let found = app.store.find_user(&query).map(|user| user.id);
        let window = app.win().id;
        app.show_found_user(window, found);
    };
    wrapper(
        "large",
        div("dialog-form")
            .child(label(t("please-input-user-account")))
            .child(input(window.key("text"), "field").change(|app, _| app.win().set("error", 0)).enter(search))
            .children(error.map(|error| label(format!("({})", t(error))).class("text-text-popup-error"))),
        vec![button_if(!text_of(app, window, "text").is_empty(), "next", search), button("cancel", close).class("min-w-[65px]")],
    )
}

/// The name of a member in a question.
fn member_name(app: &App, id: Id) -> String {
    app.store.member_of(app.here(), id).map(|member| member.display_name().to_owned()).unwrap_or_default()
}

fn block_member(app: &App, id: Id) -> El {
    let server = app.here();
    let choice = |is_on: bool, key: &str| div("flex items-center w-fit min-w-[120px] h-[22px] ml-[144px]").child(radio(is_on, |_, _| {})).child(label(t(key)));
    wrapper(
        "small pb-0",
        div("dialog-form gap-0 justify-center-safe px-0 pt-0")
            .child(
                div("dialog-question gap-[13px]")
                    .child(dialog_icon(DialogKind::Alert))
                    .child(label(tf("confirm-block-user", &[&member_name(app, id)])).class("shrink min-w-0")),
            )
            .child(label(t("block-type")).class("ml-[144px] py-[3px]"))
            .child(choice(true, "block-permanent"))
            .child(choice(false, "block-ip").class("disabled")),
        vec![
            button("confirm", move |app, _| {
                app.close();
                app.store.remove_member(server, id, -1);
            }),
            button("cancel", close),
        ],
    )
}

const TIME_UNITS: [(&str, usize); 6] = [("second", 60), ("minute", 60), ("hour", 24), ("day", 30), ("month", 12), ("year", 100)];
const DAY: i64 = 86_400;
const UNIT_SECONDS: [i64; 6] = [1, 60, 3600, DAY, 30 * DAY, 360 * DAY];
const KICK_REASONS: [&str; 5] = ["reason-spam", "reason-abuse", "reason-harassment", "reason-inappropriate-content", "reason-other"];
const OTHER_REASON_MAX: usize = 20;

fn kick(app: &App, window: &Window, id: Id, is_from_server: bool) -> El {
    let (server, name) = (app.here(), member_name(app, id));
    let channel = app.store.member(id).and_then(|member| member.channel).and_then(|id| app.store.channel_by_id(id)).map(crate::views::channel_name).unwrap_or_default();
    let question = if is_from_server { tf("confirm-kick-user-from-server", &[&name]) } else { tf("confirm-kick-user-from-channel", &[&name, &channel]) };
    // The App starts with one hour.
    let unit = if window.is("has-unit") { window.get("unit") as usize } else { 2 };
    let count = window.get("count") as usize;
    let reason = window.get("reason") as usize;
    wrapper(
        "small h-[38px] pb-0",
        // A question of several lines takes its room from the space above it, up to the one inside its own row.
        div("dialog-form gap-0 px-0 pt-0")
            .child(div("shrink h-[37px] min-h-0 -mb-[7px]"))
            .child(div("dialog-question gap-[4px]").child(dialog_icon(DialogKind::Alert)).child(label(question).class("shrink min-w-0")))
            .child(label(t("kick-time")).class("ml-[154px] py-[3px]"))
            .child(
                div("flex gap-[5px] ml-[154px]")
                    .child(select("", (1..=TIME_UNITS[unit].1).map(|n| n.to_string()).collect(), count, |app, index| app.win().set("count", index as i64)))
                    .child(select("", TIME_UNITS.iter().map(|(key, _)| t(key)).collect(), unit, |app, index| {
                        let window = app.win();
                        window.set("has-unit", 1);
                        window.set("unit", index as i64);
                        // The number stays as long as the unit has so many.
                        if window.get("count") >= TIME_UNITS[index].1 as i64 {
                            window.set("count", 0);
                        }
                    })),
            )
            .child(label(t("kick-reason")).class("mt-[5px] ml-[154px] py-[3px]"))
            .child(select("ml-[154px]", KICK_REASONS.iter().map(|key| t(key)).collect(), reason, |app, index| app.win().set("reason", index as i64)))
            .when(reason == KICK_REASONS.len() - 1, |el| {
                let limit = tf("limit-text", &[&OTHER_REASON_MAX.to_string()]);
                el.child(field(window, OTHER_REASON_MAX).class("self-center w-[250px] h-[22px] mt-[4px]").placeholder(format!("{}({limit})", t("reason"))))
            }),
        vec![
            button("confirm", move |app, _| {
                app.close();
                let until = time::now() + (count as i64 + 1) * UNIT_SECONDS[unit];
                if is_from_server {
                    app.store.remove_member(server, id, until);
                } else {
                    app.store.remove_from_channel(id, until);
                }
            }),
            button("cancel", close),
        ],
    )
}

fn member_application_setting(app: &App, window: &Window, id: Id) -> El {
    let is_on = app.store.server_by_id(id).is_some_and(|server| server.receive_apply) != window.is("changed");
    let notice = text_of(app, window, "text");
    wrapper(
        "small",
        div("dialog-form px-[40px] pt-[15px]")
            .child(label(t("apply-member-note")).class("py-[3px]"))
            .child(textarea(window.key("text"), "field w-[336px] h-[76px]").max_len(NOTE_MAX))
            // A translation that takes two lines pushes the check box down.
            .child(hint(t("apply-member-note-description")).class("w-[350px] min-h-[25px] pb-0 mt-[-1px] mb-[-5px]"))
            .child(
                div("flex items-center h-[22px]")
                    .child(checkbox(!is_on, |app, _| app.win().toggle("changed")))
                    .child(label(t("auto-reject-applications")).class("shrink min-w-0 py-[3px] pl-[5px]")),
            ),
        vec![
            button("confirm", move |app, _| {
                app.close();
                if let Some(server) = app.store.server_by_id(id).cloned() {
                    app.store.edit_server(Server { receive_apply: is_on, apply_notice: notice, ..server });
                }
            }),
            button("cancel", close),
        ],
    )
}

fn approve_friend(app: &App, window: &Window, id: Id) -> El {
    let note = text_of(app, window, "text");
    let group = chosen_group(app, window);
    wrapper(
        "large",
        div("dialog-form pt-[10px] pl-[30px]")
            .child(label(t("select-friend-group")))
            .child(friend_group_choice(app, window))
            .child(label(t("friend-note-name")))
            .child(input(window.key("text"), "field w-[178px] ml-[2px]")),
        vec![
            button("add", move |app, _| {
                app.close();
                app.store.approve_friend(id, group, note);
            })
            .class("min-w-[80px]"),
            button("cancel", close),
        ],
    )
}

fn chosen_group(app: &App, window: &Window) -> Option<Id> {
    (window.get("group") as usize).checked_sub(1).and_then(|index| app.store.friend_groups.get(index)).map(|group| group.id)
}

fn friend_group_choice(app: &App, window: &Window) -> El {
    let groups = std::iter::once(t("none")).chain(app.store.friend_groups.iter().map(|group| group.name.clone())).collect();
    div("flex gap-[10px] items-center")
        .child(select("shrink-9999! w-[180px]! min-w-[100px]!", groups, window.get("group") as usize, |app, index| app.win().set("group", index as i64)))
        .child(div("link-text relative -top-[2px] text-text-popup-link").text(t("create-friend-group")).click(|app, _| app.open(Popup::CreateFriendGroup)))
}

fn avatar(picture: &str) -> El {
    div("dialog-avatar").child(image(picture, "w-[40px] h-[40px]"))
}

/// What is under the head of an application or an invitation.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Writing,
    Sent,
    Changing,
}

fn stage(window: &Window, is_sent: bool) -> Stage {
    match (is_sent, window.is("editing")) {
        (_, true) => Stage::Changing,
        (true, false) => Stage::Sent,
        (false, false) => Stage::Writing,
    }
}

/// The buttons of an application or an invitation: to send or, when that is done, to change it.
fn sending(app: &App, window: &Window, stage: Stage, label: &str, submit: impl FnOnce(&mut App, String) + 'static) -> Vec<El> {
    if stage == Stage::Sent {
        return vec![button("modify", |app, _| app.win().set("editing", 1)), button("confirm", close)];
    }
    let text = text_of(app, window, "text");
    let send = button(label, move |app, _| {
        app.close();
        submit(app, text);
    });
    vec![send, button("cancel", close)]
}

fn apply_friend(app: &App, window: &Window, id: Id) -> El {
    let Some(user) = app.store.user_by_id(id) else { return div("popup-wrapper") };
    let stage = stage(window, app.store.has_asked(id));
    let group = chosen_group(app, window);
    let mut buttons = sending(app, window, stage, "send-request", move |app, note| {
        app.store.apply_friend(id, &note, group);
        app.say_sent("message:send-friend-application-success");
    });
    let first = buttons.remove(0).class("min-w-[80px]");
    buttons.insert(0, first);
    let head = div("flex min-h-[50px] pl-[5px]").child(avatar(&user.avatar)).child(
        div("flex flex-1 flex-col gap-[5px] min-w-0 pl-[10px]")
            .child(label(user.name.clone()).class("link-text text-text-color").click(move |app, _| app.open(Popup::UserInfo(id))))
            .child(hint(user.display_id.clone())),
    );
    let form = div("dialog-form pt-[15px]").child(label(t("apply-friend-label"))).child(head).child(div("shrink-0 h-px bg-popup-line"));
    let form = if stage == Stage::Sent {
        form.child(hint(t("friend-application-sent")).class("mt-[12px] ml-[5px]"))
    } else {
        form.child(
            div("flex flex-col gap-[5px] pt-[12px] pl-[5px]")
                .when(stage == Stage::Writing, |el| el.child(label(t("select-friend-group"))).child(friend_group_choice(app, window)))
                .child(label(t("note")).class_if(stage == Stage::Writing, "mt-[5px]"))
                .child(textarea(window.key("text"), "field w-auto h-[40px] ml-[2px]").max_len(NOTE_MAX))
                .child(hint(t("input-max-length").replace("{{max}}", &NOTE_MAX.to_string())).class("self-end")),
        )
    };
    wrapper("large", form, buttons)
}

/// Avatar with a name and a line under it, at the top of applications and invitations of voice groups.
fn head(picture: &str, name: El, line: String) -> El {
    div("flex min-h-[45px]").child(avatar(picture)).child(
        div("flex flex-1 flex-col min-w-0 -mb-[4px] pl-[10px]")
            .child(name.class("label link-text py-[4px] text-text-popup-name"))
            .child(label(line).class("pt-[5px] pb-[4px] text-text-color-quaternary")),
    )
}

/// The lower part of applications and invitations of voice groups: the text for it, or that it was sent.
fn message_part(window: &Window, stage: Stage, title: &str, sent: &str) -> El {
    if stage == Stage::Sent {
        let text = label(t(sent)).class("shrink self-start min-w-0 py-[7px]");
        return div("flex gap-[4px] mt-[20px]").child(dialog_icon(DialogKind::Success)).child(text);
    }
    div("flex flex-col").child(label(t(title)).class("py-[4px]")).child(textarea(window.key("text"), "field w-[393px] h-[55px]").max_len(NOTE_MAX))
}

const SENDING_FOOTER: &str = "small gap-[22px] pr-[22px] pb-0";

fn apply_member(app: &App, window: &Window, id: Id) -> El {
    let Some(server) = app.store.server_by_id(id) else { return div("popup-wrapper") };
    let stage = stage(window, app.store.applied.contains_key(&id));
    let notice = if server.apply_notice.is_empty() { t("none") } else { server.apply_notice.clone() };
    let buttons = sending(app, window, stage, "send-application", move |app, note| {
        app.store.apply_member(id, &note);
        app.say_sent("message:send-member-application-success");
    });
    let name = div("").text(server.name.clone());
    let form = div("dialog-form pr-[15px] pl-[30px]")
        .child(head(&server.avatar, name, format!("ID: {}", server.display_id)))
        .child(div("flex flex-col").child(label(t("apply-member-note")).class("py-px")).child(hint(notice).class("py-px")))
        .child(div("shrink-0 h-px bg-popup-line-member"))
        .child(message_part(window, stage, "member-application-description", "member-application-sent"));
    wrapper(SENDING_FOOTER, form, buttons)
}

fn invite_member(app: &App, window: &Window, id: Id) -> El {
    let server = app.here();
    let Some(member) = app.store.member_of(server, id) else { return div("popup-wrapper") };
    let stage = stage(window, app.store.invited.contains_key(&(server, id)));
    let buttons = sending(app, window, stage, "send-invitation", move |app, note| {
        app.store.invite_member(server, id, &note);
        app.say_sent("message:send-member-invitation-success");
    });
    let name = div("").text(format!("{} ({})", member.user.name, member.user.display_id));
    let form = div("dialog-form pr-[15px] pl-[30px]")
        .child(label(t("invite-member-label")).class("py-[3px]"))
        .child(head(&member.user.avatar, name, format!("{}: {}", t("contribution"), member.contribution)))
        .child(div("shrink-0 h-px bg-popup-line-member"))
        .child(message_part(window, stage, "member-invitation-description", "member-invitation-sent"));
    wrapper(SENDING_FOOTER, form, buttons)
}

/// Two lists: the friends in their groups, and those who are chosen, in the order in which they were.
fn invite_friend(app: &App, window: &Window, server: Id) -> El {
    let query = text_of(app, window, "text");
    let available = |friend: &&Friend| !friend.is_blocked && friend.relation == Relation::Friend;
    let mut listed: Vec<&Friend> = app.store.friends.iter().filter(available).filter(|friend| friend.user.name.contains(&query)).collect();
    listed.sort_by(|a, b| a.user.name.cmp(&b.user.name));
    let chosen: Vec<&Friend> = window.chosen.iter().filter_map(|id| app.store.friends.iter().filter(available).find(|friend| friend.user.id == *id)).collect();
    let row = |friend: &Friend, is_selected: bool| {
        let id = friend.user.id;
        let name = if friend.note.is_empty() { friend.user.name.clone() } else { format!("{} ({})", friend.note, friend.user.name) };
        div("invite-row friend-item")
            .key(id)
            .class_if(is_selected, "selected")
            .title(name.clone())
            .child(image(friend.user.avatar.clone(), "shrink-0 w-[20px] h-[20px]"))
            .when(friend.user.vip > 0, |el| el.child(vip_icon(friend.user.vip).class("mr-[-6px] mb-[6px]")))
            .child(div("truncate mb-[6px]").text(name))
            .click(move |app, _| {
                let chosen = &mut app.win().chosen;
                match chosen.iter().position(|other| *other == id) {
                    Some(index) => drop(chosen.remove(index)),
                    None => chosen.push(id),
                }
            })
    };
    let groups = std::iter::once((None, t("my-friends"))).chain(app.store.friend_groups.iter().map(|group| (Some(group.id), group.name.clone())));
    let friends = groups.flat_map(|(group, name)| {
        let inside: Vec<&&Friend> = listed.iter().filter(|friend| friend.group == group).collect();
        let fold = format!("invite-{}", group.unwrap_or(0));
        let is_expanded = !app.collapsed.contains(&fold);
        let title = div("flex shrink-0 gap-[6px] items-center h-[27px] px-[5px] pb-px text-text-color-secondary cursor-pointer")
            .child(div("shrink-0 w-[14px] h-[14px] bg-[url('/channel/channelIcon.png')] bg-no-repeat").class(if is_expanded { "bg-position-[-14px_0]" } else { "bg-position-[0_0]" }))
            .child(div("truncate").text(name))
            .child(div("shrink-0 ml-[-3px]").text(format!("({})", inside.len())))
            .click(move |app, _| app.toggle_collapsed(&fold));
        let rows = inside.into_iter().filter(|_| is_expanded).map(|friend| row(friend, window.chosen.contains(&friend.user.id)));
        std::iter::once(title).chain(rows).collect::<Vec<_>>()
    });
    let friends: Vec<El> = friends.collect();
    let ids: Vec<Id> = chosen.iter().map(|friend| friend.user.id).collect();
    let invite = div("invite-button").text(t("invite"));
    div("popup-wrapper pt-[14px] pr-[16px] pb-[12px] pl-[13px] bg-background")
        .child(
            div("flex shrink-0 gap-[10px] h-[34px]")
                .child(
                    div("invite-search")
                        .child(input(window.key("text"), "flex-1 min-w-0 h-full").placeholder(t("search-friend-placeholder")).hint_color("text-color-quinary"))
                        .child(div("shrink-0 w-[16px] h-[16px] bg-[url('/icon_search.png')]")),
                )
                .child(if ids.is_empty() {
                    invite.class("disabled")
                } else {
                    invite.click(move |app, _| {
                        let popup = app.win().id;
                        app.open(Popup::invite_friends(app, server, ids, move |app| app.close_window(popup)));
                    })
                }),
        )
        .child(
            div("grid flex-1 grid-cols-[189px_minmax(0,1fr)_189px] min-h-0 mt-[10px]")
                .child(div("flex flex-col overflow-y-auto bg-invite-list").key("friends").children(friends))
                .child(div("w-[18px] h-[20px] mt-[100px] mx-auto bg-[url('/channel/icon_invitespliter.png')]"))
                .child(div("flex flex-col overflow-y-auto bg-invite-list").key("chosen").children(chosen.into_iter().map(|friend| row(friend, false)))),
        )
}

const MAX_BROADCAST: usize = 300;

fn server_broadcast(app: &App, window: &Window, channel: Id) -> El {
    let is_everywhere = window.is("everywhere");
    let text = text_of(app, window, "text");
    let length = app.inputs.get(&window.key("text")).chars().count();
    let choice = |is_on: bool, key: &str, value: i64| {
        [radio(is_on, move |app, _| app.win().set("everywhere", value)), label(t(key)).class("pl-[5px]")]
    };
    wrapper(
        "small",
        // An option of several lines takes its room from the space above it.
        div("dialog-form gap-0 pt-0 pr-[15px] pl-[35px]")
            .child(div("shrink h-[25px] min-h-[4px]"))
            .child(
                div("grid grid-cols-[minmax(65px,max-content)_1fr] gap-y-[2px] items-center")
                    .child(label(t("receive-channel")))
                    .child(div("flex items-center min-h-[22px]").children(choice(!is_everywhere, "current-channel", 0)).children(choice(is_everywhere, "all-channel", 1)))
                    .child(label(t("broadcast-type")))
                    .child(
                        div("flex items-center min-h-[30px]")
                            .child(radio(true, |_, _| {}))
                            .child(label(t("text-broadcast")).class("pl-[5px]"))
                            .child(div("disabled flex items-center").child(radio(false, |_, _| {})).child(label(t("voice-broadcast")).class("pl-[5px]"))),
                    ),
            )
            .child(label(t("broadcast-content")).class("mt-[2px] py-[3px]"))
            .child(textarea(window.key("text"), "text-box w-[395px] h-[75px] mt-[5px]").max_len(MAX_BROADCAST))
            .child(hint(format!("{length}/{MAX_BROADCAST}")).class("pt-[5px] pb-[4px]")),
        vec![
            button_if(!text.is_empty(), "confirm", move |app, _| {
                app.close();
                app.store.broadcast((!is_everywhere).then_some(channel), text);
            }),
            button("cancel", close),
        ],
    )
}

fn server_app(app: &App) -> El {
    // images: channel/widget_*.png
    let entry = |icon: &str, title: &str| div("server-app").child(div("server-app-icon").bg_image(format!("channel/widget_{icon}.png"))).child(div("").text(t(title)));
    let has_show = app.store.current_server().has_show;
    div("popup-wrapper")
        .child(
            div("popup-body flex-none items-start justify-between min-h-[80px] pt-[15px] pb-[2px]")
                .child(entry("vote", "vote").class("disabled unavailable"))
                .child(entry("chnEvent", "channel-event").click(|app, _| {
                    app.close();
                    app.open(Popup::ChannelEvent);
                }))
                .child(entry("flower", "send-flower"))
                .child(entry("lottery", "scratch-card").class("disabled unavailable"))
                .child(entry("Show", "show-room").class("wide").class_if(!has_show, "disabled unavailable")),
        )
        .child(div("popup-footer flex-1"))
}

fn server_announcement(app: &App) -> El {
    let cross = "w-[16px] h-[16px] mb-[8px] cursor-pointer bg-[url('/loading_close.png')] bg-no-repeat bg-position-[-1px_-1px] hover:bg-position-[-19px_-1px] active:bg-position-[-37px_-1px]";
    div("popup-wrapper border-2 border-popup-announcement-border")
        .child(
            div("flex shrink-0 items-end justify-between h-[33px] px-[6px] bg-popup-announcement-bar border-b-2 border-b-popup-announcement-line")
                .window_drag()
                .child(
                    div("flex items-center justify-center min-w-[85px] h-[27px] -mb-px px-[3px] bg-card-background border border-popup-announcement-line rounded-t-[2px]")
                        .text(t("announcement")),
                )
                .child(div(cross).click(close)),
        )
        .child(div("flex-1 min-h-0 p-[2px] overflow-auto bg-card-background").key("text").child(markdown::view(&app.store.current_server().announcement)))
}
