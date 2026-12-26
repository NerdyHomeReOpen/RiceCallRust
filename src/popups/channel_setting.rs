//! Name, announcement, permissions and moderators of a channel.

use super::{
    button, button_if,
    forms::FIELD,
    parts::{LOCKED, Table, check, choice, field, heading, label, number, pages, search},
    server_setting::{BLOCKED, MEMBERS, announcement, blocked_table, member_table, title_row},
};
use crate::{
    app::{App, Draft, Window, close},
    data::{Channel, Id, Member, Visibility, VoiceMode, permission},
    dom::{El, div, input, select},
    i18n::t,
    text::rich,
    views,
};

const MODERATOR_TABLE: Table = Table { name: "moderators", columns: &MEMBERS, first_sort: 1 };
const BLOCKED_TABLE: Table = Table { name: "blocked", columns: &BLOCKED, first_sort: 0 };

pub fn prepare(app: &mut App, window: &mut Window, id: Id) {
    let Some(channel) = app.store.channel_by_id(id).cloned() else { return };
    let texts = [
        ("name", views::channel_name(&channel)),
        ("password", channel.password.clone()),
        ("user-limit", channel.user_limit.to_string()),
        ("queue-seconds", channel.queue_seconds.to_string()),
        ("guest-text-max", channel.guest_text_max.to_string()),
        ("guest-text-wait", channel.guest_text_wait.to_string()),
        ("guest-text-gap", channel.guest_text_gap.to_string()),
    ];
    for (name, text) in texts {
        app.inputs.set(window.key(name), text);
    }
    app.inputs.set_rich(window.key("announcement"), &rich::from_html(&channel.announcement), None);
    window.draft = Draft::Channel(Box::new(channel));
}

fn change(app: &mut App, change: impl FnOnce(&mut Channel)) {
    if let Draft::Channel(channel) = &mut app.win().draft {
        change(channel);
    }
}

fn save(app: &mut App) {
    let window = app.win();
    let keys = ["name", "password"].map(|name| window.key(name));
    let announcement = window.key("announcement");
    let Draft::Channel(channel) = std::mem::take(&mut window.draft) else { return };
    let [name, password] = keys.map(|key| app.inputs.get(&key).to_owned());
    let announcement = rich::edited(&channel.announcement, &app.inputs.rich(&announcement));
    // The lobby keeps its name, which every App translates.
    let name = if channel.is_lobby { channel.name.clone() } else { name };
    app.close();
    app.store.edit_channel(Channel { name, announcement, password, ..*channel });
}

pub fn view(app: &App, window: &Window) -> El {
    let Draft::Channel(channel) = &window.draft else { return div("popup-wrapper") };
    let is_read_only = app.store.current_server().permission < permission::CHANNEL_MOD;
    let id = channel.id;
    let members = app.store.roster(Some(id));
    let moderators: Vec<&Member> = members.iter().filter(|member| (permission::CHANNEL_MOD..permission::SERVER_ADMIN).contains(&member.permission)).collect();
    let blocked: Vec<&Member> = members.iter().filter(|member| member.is_blocked_in(id)).collect();

    let mut titles = vec![t("channel-info"), t("channel-announcement")];
    if !is_read_only {
        titles.extend(["access-permission", "speaking-permission", "text-permission"].map(t));
        titles.push(format!("{} ({})", t("channel-management"), moderators.len()));
        titles.push(format!("{} ({})", t("blacklist-management"), blocked.len()));
    }
    let page = match window.get("tab") {
        0 => info(window, channel, is_read_only),
        1 => announcement(app, window, is_read_only),
        2 => access(window, channel),
        3 => div("col").child(heading("speaking-permission")).child(
            div("col")
                .child(switch(channel.forbid_guest_queue, "forbid-guest-queue-label", |channel| &mut channel.forbid_guest_queue))
                .child(switch(channel.forbid_guest_voice, "forbid-guest-voice-label", |channel| &mut channel.forbid_guest_voice)),
        ),
        4 => text(window, channel),
        5 => div("col")
            .child(title_row(format!("{} ({})", t("channel-management"), moderators.len()), search(window, "moderators")))
            .child(member_table(app, window, &MODERATOR_TABLE, moderators)),
        _ => div("col").child(title_row(format!("{} ({})", t("blacklist"), blocked.len()), search(window, "blocked"))).child(blocked_table(
            app,
            window,
            &BLOCKED_TABLE,
            blocked,
            |member| member.channel_block.map(|(_, until)| until),
            Some(id),
        )),
    };
    let can_save = !app.inputs.get(&window.key("name")).trim().is_empty();
    let buttons = if is_read_only { vec![button("close", close)] } else { vec![button_if(can_save, "confirm", |app, _| save(app)), button("cancel", close)] };
    pages(window, titles, page, buttons)
}

fn switch(is_on: bool, key: &str, field: fn(&mut Channel) -> &mut bool) -> El {
    check(is_on, t(key), move |app, is_on| change(app, |channel| *field(channel) = is_on))
}

fn info(window: &Window, channel: &Channel, is_read_only: bool) -> El {
    let is_fixed = is_read_only || channel.is_lobby;
    let locked = |name: &str| input(window.key(name), LOCKED).class_if(channel.is_lobby, "text-text-color-senary").read_only();
    let modes = [VoiceMode::Free, VoiceMode::Admin, VoiceMode::Queue];
    let mode = modes.iter().position(|mode| *mode == channel.voice_mode).unwrap_or(0);
    let quality = |bitrate: u32, name: &str| {
        div("flex flex-col")
            .child(choice(channel.bitrate == bitrate, t(&format!("{name}-mode")), move |app| change(app, |channel| channel.bitrate = bitrate)).class_if(is_read_only, "pointer-events-none"))
            .child(div("hint-text").text(t(&format!("{name}-mode-description"))))
    };
    div("flex flex-col")
        .child(
            div("col")
                .child(
                    div("row")
                        .child(field("channel-name", if is_fixed { locked("name") } else { input(window.key("name"), FIELD).max_len(32) }))
                        .child(field(
                            "user-limit",
                            if is_fixed { locked("user-limit") } else { number(window, "user-limit", "", 0..=999, |app, value| change(app, |channel| channel.user_limit = value as u32)) },
                        )),
                )
                .child(
                    div("row")
                        .child(field(
                            "channel-mode",
                            select("", modes.map(|mode| t(mode.key())).to_vec(), mode, move |app, index| change(app, |channel| channel.voice_mode = modes[index]))
                                .class_if(is_read_only, "pointer-events-none"),
                        ))
                        .when(channel.voice_mode == VoiceMode::Queue, |el| {
                            el.child(field(
                                "queue-time",
                                if is_read_only {
                                    locked("queue-seconds")
                                } else {
                                    number(window, "queue-seconds", "", 10..=3600, |app, value| change(app, |channel| channel.queue_seconds = value as u32))
                                },
                            ))
                        }),
                ),
        )
        .child(div("w-full h-px my-[20px] bg-border"))
        .child(div("col").child(label("channel-audio-quality")).child(div("col").child(quality(64_000, "chat")).child(quality(256_000, "entertainment"))))
}

fn access(window: &Window, channel: &Channel) -> El {
    let option = |value: Visibility, key: &str, is_fixed: bool| {
        choice(channel.visibility == value, t(key), move |app| change(app, |channel| channel.visibility = value)).class_if(is_fixed, "disabled")
    };
    let is_entrance = channel.is_lobby || channel.is_reception;
    div("col").child(heading("access-permission")).child(
        div("col")
            .child(option(Visibility::Public, "anyone-can-access-label", channel.is_lobby))
            .child(option(Visibility::Member, "forbid-guest-access-label", channel.is_lobby))
            .child(option(Visibility::Readonly, "message-only-label", is_entrance))
            .child(option(Visibility::Private, "require-password-label", is_entrance))
            .when(channel.visibility == Visibility::Private, |el| {
                el.child(div("input-box").child(input(window.key("password"), FIELD).placeholder(t("require-password-placeholder")).max_len(4)))
            }),
    )
}

fn text(window: &Window, channel: &Channel) -> El {
    let limit = |name: &str, key: &str, unit: &str, max: i64, field: fn(&mut Channel) -> &mut u32| {
        div("input-box row")
            .child(label(key))
            .child(number(window, name, "w-[60px]", 0..=max, move |app, value| change(app, |channel| *field(channel) = value as u32)))
            .child(label(unit).class("ml-[3px]"))
    };
    div("col").child(heading("text-permission")).child(
        div("col")
            .child(switch(channel.forbid_text, "forbid-only-admin-text-label", |channel| &mut channel.forbid_text))
            .child(switch(channel.forbid_guest_text, "forbid-guest-text-label", |channel| &mut channel.forbid_guest_text))
            .child(switch(channel.forbid_guest_url, "forbid-guest-url-label", |channel| &mut channel.forbid_guest_url))
            .child(limit("guest-text-max", "guest-text-max-length-label", "characters", 3000, |channel| &mut channel.guest_text_max))
            .child(limit("guest-text-wait", "guest-text-wait-time-label", "second", 9999, |channel| &mut channel.guest_text_wait))
            .child(limit("guest-text-gap", "guest-text-gap-time-label", "second", 9999, |channel| &mut channel.guest_text_gap)),
    )
}
