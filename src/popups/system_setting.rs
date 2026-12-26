//! What the user can change about the program, their privacy and the hot keys.

use std::io;

use eframe::egui::{Context, Event, Key};

use super::{
    button,
    forms::FIELD,
    parts::{LOCKED, check, choice, field, heading, label, number, pages},
};
use crate::{
    actions,
    app::{App, Draft, Window, close},
    audio::Sound,
    autostart,
    dom::{El, div, input, select},
    fonts,
    i18n::{t, tf},
    views::settings::Settings,
    voice::devices::{self, Device},
};

const PAGES: [&str; 7] = ["basic-setting", "audio-setting", "voice-setting", "privacy-setting", "hot-key-setting", "sound-effect-setting", "update-setting"];

/// Name of the setting and the key Escape sets.
const HOT_KEYS: [(&str, &str); 6] = [
    ("defaultSpeakingKey", "v"),
    ("hotKeyOpenMainWindow", "F1"),
    ("hotKeyIncreaseVolume", "PageUp"),
    ("hotKeyDecreaseVolume", "PageDown"),
    ("hotKeyToggleSpeaker", "Alt+m"),
    ("hotKeyToggleMicrophone", "Alt+v"),
];

pub fn prepare(app: &mut App, window: &mut Window) {
    let mut settings = app.settings.clone();
    // The user may have changed it outside of the program.
    if let Some(autostart) = &app.autostart {
        settings.set("isAutoLaunchEnabled", autostart.is_on().into());
    }
    for name in ["statusAutoIdleMinutes", "fontSize", "updateCheckInterval"] {
        app.inputs.set(window.key(name), settings.get(name).to_string());
    }
    app.inputs.set(window.key("recordSavePath"), settings.text("recordSavePath"));
    window.draft = Draft::Settings(Box::new(settings));
    if app.has_devices {
        app.store.input_devices = devices::microphones();
        app.store.output_devices = devices::speakers();
    }
}

fn start_with_computer(app: &App, is_wanted: bool) {
    if let Some(autostart) = &app.autostart
        && autostart.is_on() != is_wanted
        && let Err(error) = autostart::own_line().ok_or(io::ErrorKind::NotFound.into()).and_then(|line| autostart.turn(is_wanted, &line))
    {
        eprintln!("starting with the computer was not changed: {error}");
    }
}

fn change(app: &mut App, change: impl FnOnce(&mut Settings)) {
    if let Draft::Settings(settings) = &mut app.win().draft {
        change(settings);
    }
}

pub fn view(app: &App, window: &Window) -> El {
    let Draft::Settings(settings) = &window.draft else { return div("popup-wrapper") };
    let page = match window.get("tab") {
        0 => basic(window, settings),
        1 => audio(app, window, settings),
        2 => voice(app, window, settings),
        3 => privacy(settings),
        4 => hot_keys(app, window, settings),
        5 => sounds(settings),
        _ => updates(window, settings),
    };
    pages(
        window,
        PAGES.iter().map(|key| t(key)).collect(),
        page,
        vec![
            button("confirm", |app, event| {
                if let Draft::Settings(settings) = std::mem::take(&mut app.win().draft) {
                    app.close();
                    start_with_computer(app, settings.is("isAutoLaunchEnabled"));
                    app.apply_settings(&event.ctx, *settings);
                }
            }),
            button("cancel", close),
        ],
    )
}

fn switch(settings: &Settings, name: &'static str, key: &str) -> El {
    check(settings.is(name), t(key), move |app, is_on| change(app, |settings| settings.set(name, i64::from(is_on))))
}

/// One of several choices: the setting `name` gets `value`.
fn option(settings: &Settings, name: &'static str, value: i64, key: &str) -> El {
    choice(settings.get(name) == value, t(key), move |app| change(app, |settings| settings.set(name, value)))
}

fn number_of(window: &Window, name: &'static str, classes: &str, range: std::ops::RangeInclusive<i64>) -> El {
    number(window, name, classes, range, move |app, value| change(app, |settings| settings.set(name, value)))
}

fn basic(window: &Window, settings: &Settings) -> El {
    let mut families = fonts::families();
    let font = settings.text("font");
    let selected = families.iter().position(|family| family == font).map_or(0, |index| index + 1);
    families.insert(0, "Arial".to_owned());
    let names = families.clone();
    div("col")
        .child(heading("general-setting"))
        .child(switch(settings, "isAutoLoginEnabled", "auto-login-label").class("disabled"))
        .child(switch(settings, "isAutoLaunchEnabled", "auto-launch-label"))
        .child(switch(settings, "isAlwaysOnTop", "always-on-top-label"))
        .child(heading("status-setting"))
        .child(
            check(settings.is("isStatusAutoIdleEnabled"), t("status-auto-idle-label-1"), |app, is_on| {
                change(app, |settings| settings.set("isStatusAutoIdleEnabled", i64::from(is_on)));
            })
            .child(number_of(window, "statusAutoIdleMinutes", "w-[50px]", 1..=60))
            .child(div("label shrink min-w-0").text(t("status-auto-idle-label-2"))),
        )
        .child(check(settings.is("isStatusAutoDndEnabled"), format!("{} {}", t("status-auto-dnd-label"), t("soon")), |_, _| {}).class("disabled"))
        .child(heading("channel-setting"))
        .child(option(settings, "channelUIMode", 0, "channel-ui-mode-classic-label"))
        .child(option(settings, "channelUIMode", 1, "channel-ui-mode-three-line-label"))
        .child(option(settings, "channelUIMode", 2, "channel-ui-mode-auto-label"))
        .child(heading("close-setting"))
        .child(option(settings, "closeToTray", 1, "close-to-tray-label"))
        .child(option(settings, "closeToTray", 0, "close-to-exit-label"))
        .child(heading("font-setting"))
        .child(
            div("row items-start")
                .child(field(
                    "font",
                    select("", families, selected, move |app, index| change(app, |settings| settings.set_text("font", if index == 0 { "" } else { &names[index] }))),
                ))
                .child(field("font-size", number_of(window, "fontSize", "", 10..=14))),
        )
}

fn audio(app: &App, window: &Window, settings: &Settings) -> El {
    // The first line follows the computer; the setting of the others is the id of the device.
    let device = |name: &'static str, devices: &[Device], usual: &str| {
        let first = devices.first().map_or_else(|| t("unknown-device"), |device| device.name.clone());
        let names = std::iter::once(format!("{} ({first})", t(usual))).chain(devices.iter().map(|device| device.name.clone())).collect();
        let ids: Vec<String> = devices.iter().map(|device| device.id.clone()).collect();
        let chosen = ids.iter().position(|id| id == settings.text(name)).map_or(0, |index| index + 1);
        select("w-full min-w-0", names, chosen, move |app, index| {
            let id = index.checked_sub(1).map_or("", |index| &ids[index]);
            change(app, |settings| settings.set_text(name, id));
        })
    };
    div("col")
        .child(heading("audio-setting"))
        .child(field("input-device", device("inputAudioDevice", &app.store.input_devices, "default-microphone")))
        .child(field("output-device", device("outputAudioDevice", &app.store.output_devices, "default-speaker")))
        .child(heading("record-setting"))
        .child(
            field(
                "record-format",
                select("", vec!["WAV".into(), "MP3".into()], settings.get("recordFormat") as usize, |app, index| {
                    change(app, |settings| settings.set("recordFormat", index as i64));
                }),
            )
            .child(field(
                "record-save-path",
                div("row").child(input(window.key("recordSavePath"), LOCKED).class("max-w-[300px]").read_only()).child(button("select-record-save-path", |app, _| {
                    let Draft::Settings(settings) = &app.win().draft else { return };
                    let Some(folder) = rfd::FileDialog::new().set_directory(settings.text("recordSavePath")).pick_folder() else { return };
                    let (key, folder) = (app.win().key("recordSavePath"), folder.to_string_lossy().into_owned());
                    change(app, |settings| settings.set_text("recordSavePath", &folder));
                    app.inputs.set(key, folder);
                })),
            )),
        )
        .child(heading("mix-setting"))
        .child(switch(settings, "isEchoCancellationEnabled", "echo-cancellation-label"))
        .child(switch(settings, "isNoiseCancellationEnabled", "noise-cancellation-label"))
        .child(switch(settings, "isMicrophoneAmplificationEnabled", "microphone-amplification-label"))
}

fn voice(app: &App, window: &Window, settings: &Settings) -> El {
    let is_key = !settings.is("isVoiceActivated");
    div("col")
        .child(heading("default-speaking-mode"))
        .child(option(settings, "isVoiceActivated", 0, "default-speaking-mode-key-label"))
        .when(is_key, |el| el.child(hot_key(app, window, settings, 0).class("max-w-[200px]")).child(label("setting-speaking-key-description").class("shrink min-w-0")))
        .child(option(settings, "isVoiceActivated", 1, "default-speaking-mode-auto-label"))
}

fn privacy(settings: &Settings) -> El {
    div("col")
        .child(heading("anti-spam-setting"))
        .child(switch(settings, "forbidFriendApplications", "forbid-friend-applications-label"))
        .child(switch(settings, "forbidShakeMessages", "forbid-shake-messages-label"))
        .child(switch(settings, "forbidMemberInvitations", "forbid-member-invitations-label"))
        .child(switch(settings, "forbidStrangerMessages", "forbid-stranger-messages-label"))
        .child(heading("privacy-setting"))
        .child(switch(settings, "shareCurrentServer", "share-current-server-label"))
        .child(switch(settings, "shareRecentServers", "share-recent-servers-label"))
        .child(switch(settings, "shareJoinedServers", "share-joined-servers-label"))
        .child(switch(settings, "shareFavoriteServers", "share-favorite-servers-label"))
        .child(heading("message-history-setting"))
        .child(check(true, t("not-save-message-history-label") + &t("soon"), |_, _| {}).class("disabled"))
}

fn hot_keys(app: &App, window: &Window, settings: &Settings) -> El {
    let labels = ["open-main-window", "increase-volume", "decrease-volume", "toggle-speaker", "toggle-microphone"];
    div("col").child(heading("hot-key-setting")).children(
        labels.into_iter().enumerate().map(|(index, name)| field(&format!("hot-key-{name}-label"), hot_key(app, window, settings, index + 1).class("max-w-[300px]"))),
    )
}

/// A field that takes the next key the user presses; `window.get("listening")` is its place in [`HOT_KEYS`] plus 1.
fn hot_key(app: &App, window: &Window, settings: &Settings, index: usize) -> El {
    let place = index as i64 + 1;
    let is_listening = window.get("listening") == place;
    let key = settings.text(HOT_KEYS[index].0);
    let conflict = app.inputs.get(&window.key("conflict"));
    let shown = if is_listening { format!("> {key} <") } else { key.to_owned() };
    div("flex flex-col w-full")
        .child(
            div(FIELD)
                .class("flex items-center cursor-text")
                .text(shown)
                .click(move |app, _| {
                    let conflict = app.win().key("conflict");
                    app.win().set("listening", place);
                    app.inputs.set(conflict, "");
                })
                .when(is_listening, |el| el.outside(|app, _| app.win().set("listening", 0))),
        )
        .when(is_listening && !conflict.is_empty(), |el| el.child(div("text-text-warning").text(tf("set-hotkey-error", &[conflict]))))
}

/// Gives a pressed key to the field that waits for one.
pub fn listen(app: &mut App, ctx: &Context) {
    let place = app.win().get("listening");
    if place == 0 {
        return;
    }
    let pressed = ctx.input(|i| {
        i.events.iter().find_map(|event| match event {
            Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
            _ => None,
        })
    });
    let Some((key, modifiers)) = pressed else { return };
    let (name, default) = HOT_KEYS[place as usize - 1];
    let mut chosen = String::new();
    match key {
        Key::Escape => chosen.push_str(default),
        Key::Backspace => {}
        _ => {
            chosen = actions::combination(key, modifiers);
            let Draft::Settings(settings) = &app.win().draft else { return };
            if HOT_KEYS.iter().any(|(other, _)| *other != name && settings.text(other) == chosen) {
                let conflict = app.win().key("conflict");
                app.inputs.set(conflict, chosen);
                return;
            }
        }
    }
    change(app, |settings| settings.set_text(name, &chosen));
    app.win().set("listening", 0);
    ctx.request_repaint();
}

fn sounds(settings: &Settings) -> El {
    /// In the order of [`Sound::ALL`].
    const LABELS: [&str; 6] = [
        "enter-channel-sound-label",
        "leave-channel-sound-label",
        "start-speaking-sound-label",
        "stop-speaking-sound-label",
        "receive-direct-message-sound-label",
        "receive-channel-message-sound-label",
    ];
    let head = |key: &str| div("flex flex-1 items-center p-[5px] bg-background-secondary border-r border-r-border cursor-pointer hover:bg-hover").text(t(key));
    let cell = || div("flex flex-1 items-center p-[5px] border-r border-r-border group-hover:bg-hover");
    let is_silent = settings.is("disableAllSoundEffect");
    div("col")
        .child(switch(settings, "disableAllSoundEffect", "disable-all-sound-effect-label"))
        .child(heading("sound-effect-setting"))
        .child(div("").text(t("sound-effect-setting-description")))
        .child(
            div("flex flex-col shrink-0 w-full h-[330px] bg-background border border-border")
                .child(
                    div("flex shrink-0 border-b border-b-border")
                        .child(head("sound-effect-type-label"))
                        .child(head("sound-effect-preview-label"))
                        .child(head("sound-effect-status-label")),
                )
                .children(Sound::ALL.into_iter().zip(LABELS).map(|(sound, key)| {
                    let name = sound.setting();
                    let is_on = settings.is(name) && !is_silent;
                    div("group flex shrink-0 border-b border-b-border")
                        .child(cell().text(t(key)))
                        .child(cell().child(
                            div("w-[17px] h-[17px] cursor-pointer bg-[url('/playback.svg')] bg-no-repeat bg-position-[0_0] bg-cover hover:bg-position-[-17px_0] active:bg-position-[-34px_0]")
                                .click(move |app, _| app.player.play(sound, app.settings.text("outputAudioDevice"))),
                        ))
                        .child(
                            cell()
                                .class("cursor-pointer")
                                .child(div("").class_if(!is_on, "text-text-color-senary").text(t(if is_on { "enable" } else { "disable" })))
                                .click(move |app, _| change(app, |settings| settings.toggle(name))),
                        )
                })),
        )
}

fn updates(window: &Window, settings: &Settings) -> El {
    div("col")
        .child(heading("update-setting"))
        .child(div("row").child(switch(settings, "isAutoCheckForUpdatesEnabled", "auto-check-for-updates-label")).child(button("check-for-updates", |_, _| {})))
        .child(
            div("row items-start")
                .child(field(
                    "update-channel-label",
                    select("w-full", vec![t("update-channel-latest-label"), t("update-channel-dev-label")], settings.get("updateChannel") as usize, |app, index| {
                        change(app, |settings| settings.set("updateChannel", index as i64));
                    }),
                ))
                .child(field("update-check-interval-label", div("input-box row").child(number_of(window, "updateCheckInterval", "", 1..=600)).child(label("minute").class("ml-[5px]")))),
        )
}
