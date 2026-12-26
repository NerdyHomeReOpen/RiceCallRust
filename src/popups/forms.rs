//! The small popups: a question, a few fields and buttons.

use super::{DialogKind, Popup, button, button_if, dialog_icon, wrapper};
use crate::{
    app::{App, Window, close},
    data::{Id, Message, MessageKind, Relation, time},
    dom::{El, div, image, input, select, textarea},
    i18n::{t, tf},
    views::{
        MESSAGE_LOOK, markdown,
        widgets::{checkbox, radio, vip_icon},
    },
};

pub const FIELD: &str = "relative w-full h-[26px] p-[2px] bg-background border border-border shadow-input-inset hover:border-border-secondary";
pub const AREA: &str = "relative w-full h-[52px] shrink-0 p-[2px] bg-background border border-border shadow-input-inset hover:border-border-secondary";

/// The texts the fields start with.
pub fn prepare(popup: &Popup, app: &mut App, window: &mut Window) {
    let store = &app.store;
    let text = match popup {
        Popup::DirectMessage(_) => return app.inputs.set_rich(window.key("message"), &[], Some(MESSAGE_LOOK)),
        Popup::EditChannelName(id) => store.channel_by_id(*id).map(|channel| channel.name.clone()).unwrap_or_default(),
        Popup::EditFriendGroupName(id) => store.friend_groups.iter().find(|group| group.id == *id).map(|group| group.name.clone()).unwrap_or_default(),
        Popup::EditFriendNote(id) => store.friend(*id).map(|friend| friend.note.clone()).unwrap_or_default(),
        Popup::EditNickname(id) => store.member(*id).and_then(|member| member.nickname.clone()).unwrap_or_default(),
        Popup::MemberApplicationSetting(id) => store.server_by_id(*id).map(|server| server.apply_notice.clone()).unwrap_or_default(),
        _ => return,
    };
    app.inputs.set(window.key("text"), text);
}

pub fn view(popup: &Popup, app: &App, window: &Window) -> Option<El> {
    Some(match popup {
        Popup::AppUpdate => app_update(app),
        Popup::ApplyFriend(id) => apply_friend(app, window, *id),
        Popup::ApplyMember(id) => apply_member(app, window, *id),
        Popup::ApproveFriend(id) => approve_friend(app, window, *id),
        Popup::BlockMember(id) => block_member(app, *id),
        Popup::ChannelPassword(id) => channel_password(window, *id),
        Popup::CreateChannel(parent) => create_channel(app, window, *parent),
        Popup::CreateFriendGroup => create_friend_group(app, window),
        Popup::EditChannelName(id) => edit_channel_name(app, window, *id),
        Popup::EditFriendGroupName(id) => edit_friend_group_name(app, window, *id),
        Popup::EditFriendNote(id) => edit_friend_note(app, window, *id),
        Popup::EditNickname(id) => edit_nickname(app, window, *id),
        Popup::InviteFriend(id) => invite_friend(app, window, *id),
        Popup::InviteMember(id) => invite_member(app, window, *id),
        Popup::KickFromChannel(id) => kick(app, window, *id, false),
        Popup::KickFromServer(id) => kick(app, window, *id, true),
        Popup::MemberApplicationSetting(id) => member_application_setting(app, window, *id),
        Popup::RtcDisconnect => rtc_disconnect(),
        Popup::SearchUser => search_user(app, window),
        Popup::ServerAnnouncement => server_announcement(app),
        Popup::ServerApp => server_app(),
        Popup::ServerBroadcast(id) => server_broadcast(app, window, *id),
        _ => return None,
    })
}

fn label(text: String) -> El {
    div("label").text(text)
}

fn text_of(app: &App, window: &Window, name: &str) -> String {
    app.inputs.get(&window.key(name)).trim().to_owned()
}

fn app_update(app: &App) -> El {
    let percent = ((app.now * 8.0) as u32 % 100).to_string();
    let width = percent.parse().unwrap_or(0.0);
    let text = t("app-update-downloading").replace("{{version}}", "1.0.0").replace("{{percent}}", &percent);
    div("popup-wrapper").child(
        div("popup-body").child(
            div("dialog-content flex-col justify-center gap-[12px] h-full")
                .child(div("dialog-message").text(text))
                .child(div("w-full h-[8px] bg-hover rounded-[4px] overflow-hidden").child(div("h-full bg-text-link").w_percent(width))),
        ),
    )
}

fn rtc_disconnect() -> El {
    wrapper(
        div("dialog-content max-h-full overflow-y-auto")
            .child(dialog_icon(DialogKind::Info))
            .child(div("dialog-message min-w-0").child(markdown::view(&tf("rtc-disconnect-message", &["1"])))),
        vec![button("confirm", close)],
    )
}

fn channel_password(window: &Window, id: Id) -> El {
    wrapper(
        div("dialog-content").child(
            div("input-box col")
                .child(label(t("please-enter-the-channel-password")))
                .child(input(window.key("text"), FIELD).max_len(4)),
        ),
        vec![
            button("confirm", move |app, _| {
                app.close();
                let user = app.store.user.id;
                app.store.move_member(user, id);
            }),
            button("cancel", close),
        ],
    )
}

fn create_channel(app: &App, window: &Window, parent: Option<Id>) -> El {
    let name = text_of(app, window, "text");
    let parent_name = parent.and_then(|id| app.store.channel_by_id(id)).map_or_else(|| t("none"), |channel| channel.name.clone());
    wrapper(
        div("dialog-content col")
            .child(div("input-box").child(label(t("parent-channel"))).child(label(parent_name)))
            .child(div("input-box").child(label(t("channel-name"))).child(input(window.key("text"), FIELD).class("flex-1").max_len(32))),
        vec![
            button_if(!name.is_empty(), "confirm", move |app, _| {
                app.close();
                app.store.create_channel(name, parent);
            }),
            button("cancel", close),
        ],
    )
}

/// One text field with a label over it.
fn one_field(window: &Window, title: String, max: usize, buttons: Vec<El>) -> El {
    wrapper(div("dialog-content").child(div("input-box col").child(label(title)).child(input(window.key("text"), FIELD).max_len(max))), buttons)
}

fn create_friend_group(app: &App, window: &Window) -> El {
    let name = text_of(app, window, "text");
    let confirm = button_if(!name.is_empty(), "confirm", move |app, _| {
        app.close();
        app.store.create_friend_group(name);
    });
    one_field(window, t("please-input-friend-group-name"), 32, vec![confirm, button("cancel", close)])
}

fn edit_channel_name(app: &App, window: &Window, id: Id) -> El {
    let name = text_of(app, window, "text");
    let save = button_if(!name.is_empty(), "save", move |app, _| {
        app.close();
        if let Some(channel) = app.store.channels.iter_mut().find(|channel| channel.id == id) {
            channel.name = name;
        }
    });
    one_field(window, t("channel-name-label"), 32, vec![save, button("cancel", close)])
}

fn edit_friend_group_name(app: &App, window: &Window, id: Id) -> El {
    let name = text_of(app, window, "text");
    let save = button_if(!name.is_empty(), "save", move |app, _| {
        app.close();
        if let Some(group) = app.store.friend_groups.iter_mut().find(|group| group.id == id) {
            group.name = name;
        }
    });
    one_field(window, t("please-input-friend-group-name"), 32, vec![save, button("cancel", close)])
}

fn edit_friend_note(app: &App, window: &Window, id: Id) -> El {
    let note = text_of(app, window, "text");
    let name = app.store.friend(id).map(|friend| friend.user.name.clone()).unwrap_or_default();
    wrapper(
        div("dialog-content").child(div("input-box col").child(label(t("friend-note-name"))).child(input(window.key("text"), FIELD).placeholder(name))),
        vec![
            button("save", move |app, _| {
                app.close();
                if let Some(friend) = app.store.friend_mut(id) {
                    friend.note = note;
                }
            }),
            button("cancel", close),
        ],
    )
}

fn edit_nickname(app: &App, window: &Window, id: Id) -> El {
    let name = app.store.member(id).map(|member| member.user.name.clone()).unwrap_or_default();
    let nickname = Some(text_of(app, window, "text")).filter(|nickname| !nickname.is_empty());
    let apply = {
        let nickname = nickname.clone();
        move |app: &mut App| {
            if let Some(member) = app.store.member_mut(id) {
                member.nickname = nickname;
            }
        }
    };
    let submit = apply.clone();
    wrapper(
        div("dialog-content col")
            .child(div("input-box").child(label(format!("{}:", t("nickname")))).child(label(name)))
            .child(div("input-box col").child(label(t("please-enter-the-member-nickname"))).child(input(window.key("text"), FIELD).max_len(32))),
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
    let query = text_of(app, window, "text");
    let has_query = !query.is_empty();
    let error = match window.get("error") {
        1 => Some("user-not-found"),
        2 => Some("user-is-friend"),
        3 => Some("cannot-add-yourself"),
        _ => None,
    };
    wrapper(
        div("dialog-content").child(
            div("input-box col relative")
                .child(label(t("please-input-user-account")))
                .child(input(window.key("text"), FIELD).change(|app, _| app.win().set("error", 0)))
                .children(error.map(|error| div("error-text absolute top-[26px] right-[5px]").text(format!("({})", t(error))))),
        ),
        vec![
            button_if(has_query, "confirm", move |app, _| {
                let found = app.store.find_user(&query).map(|user| user.id);
                let is_friend = |id: Id| app.store.friend(id).is_some_and(|friend| friend.relation == Relation::Friend);
                let error = match found {
                    None => 1,
                    Some(id) if id == app.store.user.id => 3,
                    Some(id) if is_friend(id) => 2,
                    Some(id) => {
                        app.close();
                        app.open(Popup::ApplyFriend(id));
                        return;
                    }
                };
                app.win().set("error", error);
            }),
            button("cancel", close),
        ],
    )
}

fn block_member(app: &App, id: Id) -> El {
    let name = app.store.member(id).map(|member| member.display_name().to_owned()).unwrap_or_default();
    wrapper(
        div("dialog-content").child(dialog_icon(DialogKind::Alert)).child(
            div("col")
                .child(label(tf("confirm-block-user", &[&name])))
                .child(div("input-box row").child(label(t("block-type"))).child(select("", vec![t("block-permanent"), t("block-ip")], 0, |_, _| {}))),
        ),
        vec![
            button("confirm", move |app, _| {
                app.close();
                app.store.remove_member(id, -1);
            }),
            button("cancel", close),
        ],
    )
}

const TIME_UNITS: [(&str, usize); 6] = [("second", 60), ("minute", 60), ("hour", 24), ("day", 30), ("month", 12), ("year", 100)];
const UNIT_SECONDS: [i64; 6] = [1, 60, 3600, 86_400, 2_592_000, 31_536_000];
const KICK_REASONS: [&str; 5] = ["reason-spam", "reason-abuse", "reason-harassment", "reason-inappropriate-content", "reason-other"];

fn kick(app: &App, window: &Window, id: Id, is_from_server: bool) -> El {
    let member = app.store.member(id);
    let name = member.map(|member| member.display_name().to_owned()).unwrap_or_default();
    let channel = member.and_then(|member| member.channel).and_then(|id| app.store.channel_by_id(id)).map(crate::views::channel_name).unwrap_or_default();
    let question = if is_from_server { tf("confirm-kick-user-from-server", &[&name]) } else { tf("confirm-kick-user-from-channel", &[&name, &channel]) };
    // The App starts with one hour.
    let unit = if window.is("has-unit") { window.get("unit") as usize } else { 2 };
    let count = window.get("count") as usize;
    let reason = window.get("reason") as usize;
    wrapper(
        div("dialog-content").child(dialog_icon(DialogKind::Alert)).child(
            div("col min-w-0")
                .child(div("label min-w-0 shrink").text(question))
                .child(
                    div("input-box col").child(label(t("kick-time"))).child(
                        div("row")
                            .child(select("", (1..=TIME_UNITS[unit].1).map(|n| n.to_string()).collect(), count, |app, index| app.win().set("count", index as i64)))
                            .child(select("", TIME_UNITS.iter().map(|(key, _)| t(key)).collect(), unit, |app, index| {
                                let window = app.win();
                                window.set("has-unit", 1);
                                window.set("unit", index as i64);
                                window.set("count", 0);
                            })),
                    ),
                )
                .child(
                    div("input-box col").child(label(t("kick-reason"))).child(
                        div("row")
                            .child(select("", KICK_REASONS.iter().map(|key| t(key)).collect(), reason, |app, index| app.win().set("reason", index as i64)))
                            .when(reason == KICK_REASONS.len() - 1, |el| {
                                el.child(input(window.key("text"), FIELD).placeholder(format!("{}({})", t("reason"), tf("limit-text", &["20"]))).max_len(20))
                            }),
                    ),
                ),
        ),
        vec![
            button("confirm", move |app, _| {
                app.close();
                let until = time::now() + (count as i64 + 1) * UNIT_SECONDS[unit];
                if is_from_server {
                    app.store.remove_member(id, until);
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
        div("dialog-content col")
            .child(
                div("input-box row")
                    .child(label(t("is-receive-member-application-label")))
                    .child(checkbox(is_on, |app, _| app.win().toggle("changed"))),
            )
            .child(div("input-box col").child(label(t("apply-member-note"))).child(textarea(window.key("text"), AREA).max_len(100))),
        vec![
            button("confirm", move |app, _| {
                app.close();
                if let Some(server) = app.store.servers.iter_mut().find(|server| server.id == id) {
                    server.receive_apply = is_on;
                    server.apply_notice = notice;
                }
            }),
            button("cancel", close),
        ],
    )
}

fn approve_friend(app: &App, window: &Window, id: Id) -> El {
    let note = text_of(app, window, "text");
    let group = (window.get("group") as usize).checked_sub(1).and_then(|index| app.store.friend_groups.get(index)).map(|group| group.id);
    wrapper(
        div("dialog-content col")
            .child(friend_group_choice(app, window))
            .child(div("input-box col").child(label(t("friend-note-name"))).child(input(window.key("text"), FIELD).class("max-w-[60%]"))),
        vec![
            button("add", move |app, _| {
                app.close();
                app.store.approve_friend(id, group, note);
            }),
            button("cancel", close),
        ],
    )
}

fn friend_group_choice(app: &App, window: &Window) -> El {
    let groups = std::iter::once(t("none")).chain(app.store.friend_groups.iter().map(|group| group.name.clone())).collect();
    div("input-box col").child(label(t("select-friend-group"))).child(
        div("row")
            .child(select("", groups, window.get("group") as usize, |app, index| app.win().set("group", index as i64)))
            .child(div("link-text").text(t("create-friend-group")).click(|app, _| app.open(Popup::CreateFriendGroup))),
    )
}

/// Avatar with a name and a line under it, at the top of applications and invitations.
fn person(avatar: String, name: El, line: String) -> El {
    div("row")
        .child(
            div("relative self-center w-[40px] h-[40px] mr-[5px]")
                .child(image(avatar, "w-[40px] h-[40px]"))
                .child(div("absolute -top-px -left-px z-1 w-[42px] h-[42px] bg-[url('/channel/server_logo_border.svg')] bg-no-repeat bg-cover")),
        )
        .child(div("flex flex-1 flex-col justify-around h-full").child(name).child(div("sub-text").text(line)))
}

const LINE: &str = "w-full my-[5px] border-b border-b-border";

/// The three states of an application: writing it, sent, changing it.
fn application(window: &Window, head: Vec<El>, extra: Option<El>, sent: &str, is_sent: bool, submit: impl FnOnce(&mut App, String) + 'static, app: &App) -> El {
    let is_editing = window.is("editing");
    let text = text_of(app, window, "text");
    let body = div("popup-content col").children(head).child(div(LINE));
    if is_sent && !is_editing {
        return wrapper(body.child(div("hint-text").text(t(sent))), vec![button("modify", |app, _| app.win().set("editing", 1)), button("confirm", close)]);
    }
    wrapper(
        body.children(extra.filter(|_| !is_editing)).child(div("input-box col").child(label(t("note"))).child(textarea(window.key("text"), AREA))),
        vec![
            button("submit", move |app, _| {
                app.close();
                submit(app, text);
            }),
            button("cancel", close),
        ],
    )
}

fn apply_friend(app: &App, window: &Window, id: Id) -> El {
    let Some(user) = app.store.user_by_id(id) else { return div("popup-wrapper") };
    let name = div("link-text").text(user.name.clone()).click(move |app, _| app.open(Popup::UserInfo(id)));
    let is_sent = app.store.friend(id).is_some_and(|friend| friend.relation == Relation::Pending);
    application(
        window,
        vec![label(t("apply-friend-label")), person(user.avatar.clone(), name, user.display_id.clone())],
        Some(friend_group_choice(app, window)),
        "friend-application-sent",
        is_sent,
        move |app, _| {
            app.store.apply_friend(id);
            app.open(Popup::dialog(DialogKind::Success, "message:send-friend-application-success"));
        },
        app,
    )
}

fn apply_member(app: &App, window: &Window, id: Id) -> El {
    let Some(server) = app.store.server_by_id(id) else { return div("popup-wrapper") };
    let notice = if server.apply_notice.is_empty() { t("none") } else { server.apply_notice.clone() };
    application(
        window,
        vec![
            person(server.avatar.clone(), div("link-text").text(server.name.clone()), format!("ID: {}", server.display_id)),
            div("input-box col").child(label(t("apply-member-note"))).child(div("hint-text").text(notice)),
        ],
        None,
        "member-application-sent",
        app.main_window().is("member-applied"),
        |app, _| {
            app.main_window_mut().set("member-applied", 1);
            app.open(Popup::dialog(DialogKind::Success, "message:send-member-application-success"));
        },
        app,
    )
}

fn invite_member(app: &App, window: &Window, id: Id) -> El {
    let Some(member) = app.store.member(id) else { return div("popup-wrapper") };
    let name = div("link-text").text(format!("{} ({})", member.user.name, member.user.display_id));
    application(
        window,
        vec![label(t("invite-member-label")), person(member.user.avatar.clone(), name, format!("{}: {}", t("contribution"), member.contribution))],
        None,
        "member-invitation-sent",
        false,
        |app, _| app.open(Popup::dialog(DialogKind::Success, "message:send-member-invitation-success")),
        app,
    )
}

fn invite_friend(app: &App, window: &Window, server: Id) -> El {
    let query = text_of(app, window, "text").to_lowercase();
    let friends: Vec<_> = app
        .store
        .friends
        .iter()
        .filter(|friend| !friend.is_blocked && friend.relation == Relation::Friend && friend.user.name.to_lowercase().contains(&query))
        .collect();
    let is_chosen = |id: Id| window.chosen.contains(&id);
    let count = window.chosen.len();
    let choose = |ids: Vec<Id>, is_on: bool| {
        move |app: &mut App, _: &crate::dom::Event| {
            let chosen = &mut app.win().chosen;
            for id in ids {
                if is_on {
                    chosen.insert(id);
                } else {
                    chosen.remove(&id);
                }
            }
        }
    };
    let all: Vec<Id> = friends.iter().map(|friend| friend.user.id).collect();
    let is_all = all.iter().all(|id| is_chosen(*id));
    let groups = std::iter::once((None, t("my-friends"))).chain(app.store.friend_groups.iter().map(|group| (Some(group.id), group.name.clone())));
    let rows = groups.flat_map(|(group, name)| {
        let inside: Vec<_> = friends.iter().filter(|friend| friend.group == group).collect();
        let ids: Vec<Id> = inside.iter().map(|friend| friend.user.id).collect();
        let is_all = ids.iter().all(|id| is_chosen(*id));
        let fold = format!("invite-{}", group.unwrap_or(0));
        let is_expanded = !app.collapsed.contains(&fold);
        let head = div("flex gap-[2px] items-center h-[25px] p-[5px]").child(checkbox(is_all, choose(ids, !is_all))).child(
            div("flex flex-row gap-[5px] items-center")
                .child(div("min-w-[14px] min-h-[14px] bg-[url('/channel/channelIcon.svg')] bg-no-repeat").class(if is_expanded { "bg-position-[-14px_0]" } else { "bg-position-[0_0]" }))
                .child(div("").text(name))
                .child(div("").text(format!("({})", inside.len())))
                .click(move |app, _| app.toggle_collapsed(&fold)),
        );
        let tabs = inside.into_iter().filter(|_| is_expanded).map(|friend| {
            let id = friend.user.id;
            let is_on = is_chosen(id);
            let name = if friend.note.is_empty() { friend.user.name.clone() } else { format!("{} ({})", friend.note, friend.user.name) };
            div("relative flex gap-[5px] items-center justify-start p-[5px] pl-[20px]")
                .key(id)
                .class(if is_on { "bg-selected" } else { "hover:bg-hover" })
                .child(checkbox(is_on, |_, _| {}))
                .child(image(friend.user.avatar.clone(), "w-[25px] h-[25px]"))
                .child(div("flex flex-row items-center").when(friend.user.vip > 0, |el| el.child(vip_icon(friend.user.vip))).child(div("truncate font-bold").text(name)))
                .click(choose(vec![id], !is_on))
        });
        std::iter::once(head).chain(tabs).collect::<Vec<_>>()
    });
    let rows: Vec<El> = rows.collect();
    div("popup-wrapper")
        .child(
            div("flex flex-1 items-center justify-center w-full max-h-[45px] border-b border-b-border")
                .child(
                    div("min-w-[80%]").child(
                        div("group flex items-center pl-[10px] mr-[10px] border border-border rounded-[5px]")
                            .child(div("min-w-[20px] min-h-[20px] bg-[url('/channel/channel_search.svg')] bg-no-repeat bg-position-[0_0] group-hover:bg-position-[-20px_0]"))
                            .child(input(window.key("text"), "flex-1 w-[125px] p-[5px]").placeholder(t("search-friend-placeholder"))),
                    ),
                )
                .child(button_if(count > 0, "invite", move |app, _| {
                    let name = app.store.server_by_id(server).map(|server| server.name.clone()).unwrap_or_default();
                    let chosen: Vec<Id> = app.win().chosen.iter().copied().collect();
                    let popup = app.win().id;
                    app.open(Popup::confirm(tf("invite-friend-to-server-confirm", &[&count.to_string(), &name]), move |app| {
                        let id = app.store.server_by_id(server).map(|server| server.display_id.clone()).unwrap_or_default();
                        for friend in &chosen {
                            app.store.send_direct_message(*friend, &format!("https://ricecall.com/join?serverDisplayId={id}"));
                        }
                        app.close_window(popup);
                    }));
                })),
        )
        .child(
            div("popup-body").child(
                div("flex flex-1 flex-col min-w-0 min-h-0 p-[10px]")
                    .child(
                        div("row").child(
                            div("flex items-center p-[5px] text-[14px]")
                                .child(checkbox(is_all, choose(all, !is_all)))
                                .text(format!("{} {}", t("select-all"), tf("invite-total-for", &[&count.to_string()]))),
                        ),
                    )
                    .child(div("flex flex-1 flex-col min-h-0 overflow-y-auto").children(rows)),
            ),
        )
}

const MAX_BROADCAST: usize = 300;

fn server_broadcast(app: &App, window: &Window, channel: Id) -> El {
    let is_everywhere = window.is("everywhere");
    let text = text_of(app, window, "text");
    let length = app.inputs.get(&window.key("text")).chars().count();
    let choice = |is_on: bool, title: String, value: i64| {
        div("input-box row w-fit").child(radio(is_on, move |app, _| app.win().set("everywhere", value))).child(label(title))
    };
    wrapper(
        div("dialog-content col")
            .child(
                div("row")
                    .child(label(t("receive-channel")))
                    .child(choice(!is_everywhere, t("current-channel"), 0))
                    .child(choice(is_everywhere, t("all-channel"), 1)),
            )
            .child(
                div("row")
                    .child(label(t("broadcast-type")))
                    .child(div("input-box row w-fit").child(radio(true, |_, _| {})).child(label(t("text-broadcast"))))
                    .child(div("input-box row disabled w-fit").child(radio(false, |_, _| {})).child(label(format!("{} {}", t("voice-broadcast"), t("soon"))))),
            )
            .child(
                div("input-box col")
                    .child(label(t("broadcast-content")))
                    .child(textarea(window.key("text"), AREA).class("min-h-[90px]").max_len(MAX_BROADCAST))
                    .child(div("hint-text").text(format!("{length}/{MAX_BROADCAST}"))),
            ),
        vec![
            button_if(!text.is_empty(), "confirm", move |app, _| {
                app.close();
                if is_everywhere || app.store.channel == channel {
                    app.store.action_message = Some(Message { kind: MessageKind::Alert, sender: None, content: text, at: time::now() });
                }
            }),
            button("cancel", close),
        ],
    )
}

fn server_app() -> El {
    let entry = |icon: &'static str, title: &str| {
        div("flex flex-col items-center w-[55px] cursor-pointer")
            .child(div("w-[44px] h-[44px] bg-position-[-44px_0]").bg_image(icon))
            .child(div("mt-[4px] text-[12px] text-center whitespace-nowrap").text(t(title)))
    };
    let body = div("flex gap-[8px] items-center justify-evenly w-full h-[80px] bg-[url('/channel/dialog_body_bg.svg')] bg-no-repeat bg-center bg-cover")
        .child(entry("channel/widget_vote.svg", "vote").class("disabled"))
        .child(entry("channel/widget_chnEvent.svg", "channel-event").click(|app, _| {
            app.close();
            app.open(Popup::ChannelEvent);
        }))
        .child(entry("channel/widget_flower.svg", "send-flower"))
        .child(entry("channel/widget_lottery.svg", "scratch-card").class("disabled"))
        .child(entry("channel/widget_Show.svg", "show-room").class("disabled"));
    wrapper(body, vec![div("min-h-[27px]")])
}

fn server_announcement(app: &App) -> El {
    div("popup-wrapper")
        .child(
            div("relative flex flex-row shrink-0 items-center justify-between bg-footer-background")
                .window_drag()
                .child(
                    div("flex flex-row self-end mt-[5px] ml-[10px]")
                        .child(div("px-[30px] py-[5px] text-[14px] bg-background border-t border-x border-t-border border-x-border rounded-t-[5px]").text(t("announcement"))),
                )
                .child(
                    div("flex items-center justify-center p-[10px]").child(
                        div("block w-[14px] h-[14px] cursor-pointer bg-[url('/im/btn-close.svg')] bg-no-repeat bg-position-[0_0] bg-cover hover:bg-position-[-14px_0] active:bg-position-[-28px_0]").click(close),
                    ),
                ),
        )
        .child(
            div("flex flex-1 flex-col min-h-0 p-[10px] overflow-y-auto bg-background").child(markdown::view(&app.store.current_server().announcement)),
        )
}
