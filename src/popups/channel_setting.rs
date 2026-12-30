//! Name, announcement, permissions and moderators of a channel.

use super::{
    button, button_if, editor,
    parts::{Table, check, choice, label, locked, number, number_with_buttons, pages, title},
    server_setting::{BLOCKED, FOOTER, LIST_PAGE, MEMBERS, announcement, blocked_table, member_table, numbered},
};
use crate::{
    app::{App, Draft, Window, close},
    data::{Channel, Id, Member, Visibility, VoiceMode, permission},
    dom::{El, div, input, select},
    i18n::t,
    views,
};

const MODERATOR_TABLE: Table = Table { name: "moderators", columns: &MEMBERS, first_sort: 1, has_checks: false };
const BLOCKED_TABLE: Table = Table { name: "blocked", columns: &BLOCKED, first_sort: 0, has_checks: false };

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
    editor::prepare(app, window, &channel.announcement, true);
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
    let Draft::Channel(channel) = std::mem::take(&mut window.draft) else { return };
    let [name, password] = keys.map(|key| app.inputs.get(&key).to_owned());
    let announcement = editor::result(app, app.window(), &channel.announcement, true);
    // The lobby keeps its name, which every App translates.
    let name = if channel.is_lobby { channel.name.clone() } else { name };
    app.close();
    app.store.edit_channel(Channel { name, announcement, password, ..*channel });
}

pub fn view(app: &App, window: &Window) -> El {
    let Draft::Channel(channel) = &window.draft else { return div("popup-wrapper") };
    let is_read_only = app.store.level_in(channel.id) < permission::CHANNEL_MOD;
    let id = channel.id;
    let members = app.store.members_of_channel(id);
    let moderators: Vec<&Member> = members.iter().filter(|member| (permission::CHANNEL_MOD..permission::SERVER_ADMIN).contains(&member.permission)).collect();
    let blocked: Vec<&Member> = members.iter().filter(|member| member.is_blocked_in(id)).collect();

    let mut titles = vec![t("channel-info"), t("channel-announcement")];
    if !is_read_only {
        titles.extend(["access-permission", "speaking-permission", "text-permission"].map(t));
        titles.push(format!("{} ({})", t("channel-management"), moderators.len()));
        titles.push(format!("{} ({})", t("blacklist-management"), blocked.len()));
    }
    const PAGE: &str = "setting-page pt-[10px] pr-[13px] pl-[15px]";
    let page = match window.get("tab") {
        0 => info(window, channel, is_read_only),
        1 => announcement(app, window, &channel.announcement, is_read_only, true),
        2 => div(PAGE).child(title("access-permission")).child(access(window, channel)),
        3 => div(PAGE).child(title("speaking-permission")).child(
            div("setting-group pt-[15px]")
                .child(switch(channel.forbid_guest_queue, "forbid-guest-queue-label", |channel| &mut channel.forbid_guest_queue))
                .child(switch(channel.forbid_guest_voice, "forbid-guest-voice-label", |channel| &mut channel.forbid_guest_voice)),
        ),
        4 => div(PAGE).child(title("text-permission")).child(text(window, channel)),
        5 => div(LIST_PAGE).child(member_table(app, window, &MODERATOR_TABLE, "channel-management", moderators, Some(id))),
        _ => {
            let title = format!("{} ({})", t("blacklist"), blocked.len());
            let until = |member: &Member| member.channel_block.map(|(_, until)| until);
            div(LIST_PAGE).child(blocked_table(app, window, &BLOCKED_TABLE, blocked, until, Some(id), Some(title), None))
        }
    };
    let can_save = !app.inputs.get(&window.key("name")).trim().is_empty() && editor::is_video_valid(app, window);
    let buttons = if is_read_only { vec![button("close", close)] } else { vec![button_if(can_save, "save", |app, _| save(app)), button("cancel", close)] };
    pages(window, numbered(titles), page, FOOTER, buttons)
}

fn switch(is_on: bool, key: &str, field: fn(&mut Channel) -> &mut bool) -> El {
    check(is_on, t(key), move |app, is_on| change(app, |channel| *field(channel) = is_on)).class("min-h-[30px]")
}

fn info(window: &Window, channel: &Channel, is_read_only: bool) -> El {
    // The lobby keeps its name and takes everybody.
    let fixed = |name: &str, classes: &'static str| {
        let field = locked(window, name, classes);
        if channel.is_lobby { div("disabled flex flex-col").child(field) } else { field }
    };
    let is_fixed = is_read_only || channel.is_lobby;
    let modes = [VoiceMode::Free, VoiceMode::Admin, VoiceMode::Queue];
    let mode = modes.iter().position(|mode| *mode == channel.voice_mode).unwrap_or(0);
    let quality = |bitrate: u32, name: &str| {
        choice(channel.bitrate == bitrate, t(&format!("{name}-mode")), move |app| change(app, |channel| channel.bitrate = bitrate)).class_if(is_read_only, "pointer-events-none")
    };
    let hint = |key: &str| label(key).class("text-text-popup-hint");
    let column = |classes: &'static str, key: &str, field: El| div("flex flex-col").class(classes).child(label(key).class("min-h-[23px]")).child(field);
    let name = if is_fixed { fixed("name", "h-[23px]") } else { input(window.key("name"), "field h-[23px]").max_len(32) };
    let limit = if is_fixed {
        fixed("user-limit", "w-[70px] h-[23px]")
    } else {
        number_with_buttons(window, "user-limit", "w-[70px] h-[23px]", 0..=999, |app, value| change(app, |channel| channel.user_limit = value as u32))
    };
    let seconds = || {
        if is_read_only {
            locked(window, "queue-seconds", "w-[128px] h-[24px]")
        } else {
            number_with_buttons(window, "queue-seconds", "w-[128px] h-[24px]", 10..=3600, |app, value| change(app, |channel| channel.queue_seconds = value as u32))
        }
    };
    let mode = select("tall w-full!", modes.map(|mode| t(mode.key())).to_vec(), mode, move |app, index| change(app, |channel| channel.voice_mode = modes[index]))
        .class_if(is_read_only, "pointer-events-none");
    div("setting-page pt-[20px] pr-[15px] pl-[17px]")
        .child(div("flex shrink-0 gap-[14px] items-end").child(column("shrink-0 w-[200px]", "channel-name", name)).child(column("flex-1 min-w-0", "user-limit", limit)))
        .child(
            div("flex shrink-0 gap-[20px] items-end mt-[15px]")
                .child(column("shrink-0 min-w-[150px]", "channel-mode", mode))
                .when(channel.voice_mode == VoiceMode::Queue, |el| el.child(column("flex-1 min-w-0", "queue-time", seconds()))),
        )
        .child(div("shrink-0 w-[400px] max-w-full h-px mt-[23px] mb-[20px] bg-popup-box-border"))
        .child(label("channel-audio-quality"))
        .child(quality(64_000, "chat"))
        .child(hint("chat-mode-description").class("mb-[20px]"))
        .child(quality(256_000, "entertainment"))
        .child(hint("entertainment-mode-description"))
}

fn access(window: &Window, channel: &Channel) -> El {
    let option = |value: Visibility, key: &str, is_fixed: bool| {
        choice(channel.visibility == value, t(key), move |app| change(app, |channel| channel.visibility = value)).class("min-h-[30px]").class_if(is_fixed, "disabled")
    };
    let is_entrance = channel.is_lobby || channel.is_reception;
    let password = input(window.key("password"), "field w-[300px] max-w-full h-[23px]").placeholder(t("require-password-placeholder")).max_len(4);
    div("setting-group pt-[15px]")
        .child(option(Visibility::Public, "anyone-can-access-label", channel.is_lobby))
        .child(option(Visibility::Private, "require-password-label", is_entrance))
        // The place of the password stays empty until it is asked for, so the rows below do not move.
        .child(div("shrink-0 h-[25px] pl-[25px]").when(channel.visibility == Visibility::Private, |el| el.child(password)))
        .child(option(Visibility::Member, "forbid-guest-access-label", channel.is_lobby))
        .child(option(Visibility::Readonly, "message-only-label", is_entrance))
}

fn text(window: &Window, channel: &Channel) -> El {
    let limit = |name: &str, key: &str, unit: &str, max: i64, field: fn(&mut Channel) -> &mut u32| {
        div("setting-row gap-0 min-h-[30px] ml-[20px]")
            .child(div("setting-label shrink-1!").text(format!("{}:", t(key))))
            .child(number(window, name, "shrink-0 w-[50px]", 0..=max, move |app, value| change(app, |channel| *field(channel) = value as u32)))
            .child(div("shrink-0 py-[3px] pr-[3px] ml-[8px]").text(t(unit)))
    };
    div("setting-group pt-[15px]")
        .child(switch(channel.forbid_text, "forbid-only-admin-text-label", |channel| &mut channel.forbid_text))
        .child(switch(channel.forbid_guest_text, "forbid-guest-text-label", |channel| &mut channel.forbid_guest_text))
        .child(switch(channel.forbid_guest_url, "forbid-guest-url-label", |channel| &mut channel.forbid_guest_url))
        .child(limit("guest-text-max", "guest-text-max-length-label", "characters", 3000, |channel| &mut channel.guest_text_max))
        .child(limit("guest-text-wait", "guest-text-wait-time-label", "second", 9999, |channel| &mut channel.guest_text_wait))
        .child(limit("guest-text-gap", "guest-text-gap-time-label", "second", 9999, |channel| &mut channel.guest_text_gap))
}
