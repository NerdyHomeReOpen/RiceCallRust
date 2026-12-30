//! What the user can change about the program, their privacy and the hot keys.

use std::io;

use eframe::egui::{Context, Event, Key};

use super::{
    button,
    parts::{check, choice, label, locked, number, number_with_buttons, pages, title},
};
use crate::{
    actions,
    app::{App, Draft, Window, close},
    audio::Sound,
    autostart,
    dom::{El, div, select},
    fonts,
    i18n::{t, tf},
    views::{settings::Settings, widgets::checkbox},
    voice::devices::{self, Device},
};

/// The voice page opens from the menu of the microphone button.
pub const VOICE_PAGE: i64 = 2;

/// The names of the pages, and which of them exist.
const PAGES: [(&str, bool); 10] = [
    ("basic-setting", true),
    ("audio-setting", true),
    ("voice-setting", true),
    ("privacy-setting", true),
    ("hot-key-setting", true),
    ("file-management", true),
    ("sound-effect-setting", true),
    ("game-overlay", false),
    ("discord-connection", false),
    ("update-setting", true),
];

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
        1 => audio(app, settings),
        VOICE_PAGE => voice(app, window, settings),
        3 => privacy(settings),
        4 => hot_keys(app, window, settings),
        5 => files(window, settings),
        6 => sounds(settings),
        _ => updates(window, settings),
    };
    let titles = PAGES.into_iter().enumerate().map(|(index, (key, exists))| (exists.then_some(index as i64), t(key))).collect();
    let save = button("save", |app, event| {
        if let Draft::Settings(settings) = std::mem::take(&mut app.win().draft) {
            app.close();
            start_with_computer(app, settings.is("isAutoLaunchEnabled"));
            app.apply_settings(&event.ctx, *settings);
        }
    });
    pages(window, titles, page, "", vec![save, button("cancel", close)])
}

fn switch(settings: &Settings, name: &'static str, key: &str) -> El {
    check(settings.is(name), t(key), move |app, is_on| change(app, |settings| settings.set(name, i64::from(is_on))))
}

/// One of several choices: the setting `name` gets `value`.
fn option(settings: &Settings, name: &'static str, value: i64, key: &str) -> El {
    choice(settings.get(name) == value, t(key), move |app| change(app, |settings| settings.set(name, value)))
}

/// A function that does not exist yet.
fn later(is_on: bool, key: &str) -> El {
    check(is_on, t(key), |_, _| {}).class("disabled")
}

fn later_choice(key: &str) -> El {
    choice(false, t(key), |_| {}).class("disabled")
}

fn number_of(window: &Window, name: &'static str, classes: &'static str, range: std::ops::RangeInclusive<i64>) -> El {
    let act = move |app: &mut App, value| change(app, |settings| settings.set(name, value));
    // The App shows no buttons where the number stands in a sentence.
    if name == "statusAutoIdleMinutes" { number(window, name, classes, range, act) } else { number_with_buttons(window, name, classes, range, act) }
}

fn group() -> El {
    div("setting-group")
}

fn basic(window: &Window, settings: &Settings) -> El {
    let mut families = fonts::families();
    let font = settings.text("font");
    // The chosen font may no longer be on this computer. Without its name the menu would show the default font as chosen.
    if !font.is_empty() && !families.iter().any(|family| family == font) {
        families.insert(0, font.to_owned());
    }
    let selected = families.iter().position(|family| family == font).map_or(0, |index| index + 1);
    families.insert(0, t("default-font"));
    let names = families.clone();
    let fonts = select("flex-1! min-w-0! max-w-[180px]!", families, selected, move |app, index| {
        change(app, |settings| settings.set_text("font", if index == 0 { "" } else { &names[index] }));
    });
    let idle = div("setting-row")
        .child(checkbox(settings.is("isStatusAutoIdleEnabled"), |app, _| change(app, |settings| settings.toggle("isStatusAutoIdleEnabled"))))
        .child(
            div("flex flex-wrap gap-x-[3px] items-center min-w-0")
                .child(div("py-[3px]").text(t("status-auto-idle-label-1")))
                .child(number_of(window, "statusAutoIdleMinutes", "w-[30px]", 1..=60))
                .child(div("py-[3px]").text(t("status-auto-idle-label-2"))),
        );
    div("setting-page")
        .child(title("general-setting"))
        .child(
            group()
                .child(switch(settings, "isAutoLoginEnabled", "auto-login-label").class("disabled"))
                .child(switch(settings, "isAutoLaunchEnabled", "auto-launch-label"))
                .child(switch(settings, "isAlwaysOnTop", "always-on-top-label")),
        )
        .child(title("status-setting").class("mt-[6px]"))
        .child(group().child(idle).child(later(settings.is("isStatusAutoDndEnabled"), "status-auto-dnd-label")))
        .child(title("channel-setting").class("mt-[6px]"))
        .child(
            group()
                .child(option(settings, "channelUIMode", 0, "channel-ui-mode-classic-label"))
                .child(option(settings, "channelUIMode", 1, "channel-ui-mode-three-line-label"))
                .child(option(settings, "channelUIMode", 2, "channel-ui-mode-auto-label")),
        )
        .child(title("close-setting").class("mt-[6px]"))
        .child(group().child(option(settings, "closeToTray", 1, "close-to-tray-label")).child(option(settings, "closeToTray", 0, "close-to-exit-label")))
        .child(title("font-setting").class("mt-[6px]"))
        .child(
            group().child(
                div("setting-row")
                    .child(div("shrink-0 px-[3px] py-[3px]").text(t("font")))
                    .child(fonts)
                    .child(div("shrink-0 py-[3px] pr-[3px] pl-[15px]").text(t("font-size")))
                    .child(number_of(window, "fontSize", "w-[50px]", 10..=14)),
            ),
        )
}

fn audio(app: &App, settings: &Settings) -> El {
    // The first line follows the computer; the setting of the others is the id of the device.
    let device = |name: &'static str, devices: &[Device], usual: &str| {
        let first = devices.first().map_or_else(|| t("unknown-device"), |device| device.name.clone());
        let names = std::iter::once(format!("{} ({first})", t(usual))).chain(devices.iter().map(|device| device.name.clone())).collect();
        let ids: Vec<String> = devices.iter().map(|device| device.id.clone()).collect();
        let chosen = ids.iter().position(|id| id == settings.text(name)).map_or(0, |index| index + 1);
        select("w-[280px]! min-w-0! mb-px ml-[5px]", names, chosen, move |app, index| {
            let id = index.checked_sub(1).map_or("", |index| &ids[index]);
            change(app, |settings| settings.set_text(name, id));
        })
    };
    let effect = div("setting-row disabled min-h-[23px] pb-px")
        .child(div("check"))
        .child(div("min-w-[47px] py-[3px]").text(t("mix-effect-label")))
        .child(select("w-[150px]!", Vec::new(), 0, |_, _| {}));
    let small = |el: El| el.class("small");
    div("setting-page")
        .child(title("advanced-setting").class("min-h-[20px]"))
        .child(
            group()
                .child(label("output-device").class("min-h-[18px] py-0"))
                .child(device("outputAudioDevice", &app.store.output_devices, "default-speaker"))
                .child(label("input-device").class("min-h-[18px] py-0 mt-[2px]"))
                .child(device("inputAudioDevice", &app.store.input_devices, "default-microphone"))
                .child(div("button disabled min-w-[100px] mt-[5px] ml-[5px]").text(t("voice-test"))),
        )
        .child(title("audio-effect").class("mt-[3px]"))
        .child(
            group()
                .child(effect)
                .child(small(later_choice("mix-setting-auto-label")))
                .child(small(choice(true, t("mix-setting-manual-label"), |_| {})))
                .child(
                    div("flex flex-col pl-[20px]")
                        .child(small(switch(settings, "isEchoCancellationEnabled", "echo-cancellation-label")))
                        .child(small(switch(settings, "isNoiseCancellationEnabled", "noise-cancellation-label")))
                        .child(small(switch(settings, "isMicrophoneAmplificationEnabled", "microphone-amplification-label"))),
                ),
        )
        .child(div("h-[22px] min-h-[3px]"))
        .child(title("mix-mode-setting"))
        .child(
            group()
                .child(small(later(false, "manual-mix-mode-label")))
                .child(div("flex flex-col pl-[20px]").child(small(later_choice("mix-all-source-label"))).child(small(later_choice("mix-app-source-label")))),
        )
}

fn voice(app: &App, window: &Window, settings: &Settings) -> El {
    let is_auto = settings.is("isVoiceActivated");
    let conflict = conflict(app, window, 0);
    let hint = conflict.clone().unwrap_or_else(|| t("setting-speaking-key-description"));
    let key = div("flex flex-col pl-[30px]").child(
        div("flex shrink-0 flex-col").child(key_field(window, settings, 0, "w-[216px]")).child(div("setting-label").class_if(conflict.is_some(), "error-text").text(hint)),
    );
    div("setting-page").child(title("default-speaking-mode")).child(
        group()
            .child(option(settings, "isVoiceActivated", 0, "default-speaking-mode-key-label"))
            .when(!is_auto, |el| el.child(key))
            .child(option(settings, "isVoiceActivated", 1, "default-speaking-mode-auto-label").class("my-[10px]"))
            .when(is_auto, |el| el.child(later(false, "manual-sensitivity-label").class("mt-[-5px] mb-[5px] ml-[20px]")))
            .child(later(false, "speaking-mode-auto-key-label")),
    )
}

fn privacy(settings: &Settings) -> El {
    let switch = |name: &'static str, key: &str| switch(settings, name, key).class("min-h-[25px] pb-px");
    div("setting-page")
        .child(title("anti-spam-setting"))
        .child(
            group()
                .class("gap-[5px]")
                .child(switch("forbidFriendApplications", "forbid-friend-applications-label"))
                .child(switch("forbidShakeMessages", "forbid-shake-messages-label"))
                .child(switch("forbidMemberInvitations", "forbid-member-invitations-label"))
                .child(switch("forbidStrangerMessages", "forbid-stranger-messages-label")),
        )
        .child(title("privacy-setting").class("mt-[10px]"))
        .child(
            group()
                .class("gap-[5px]")
                .child(switch("shareCurrentServer", "share-current-server-label"))
                .child(switch("shareRecentServers", "share-recent-servers-label"))
                .child(switch("shareJoinedServers", "share-joined-servers-label"))
                .child(switch("shareFavoriteServers", "share-favorite-servers-label")),
        )
        .child(title("message-history-setting"))
        .child(group().child(later(true, "not-save-message-history-label").class("min-h-[25px] pb-px")))
}

fn hot_keys(app: &App, window: &Window, settings: &Settings) -> El {
    let name = |key: &str, error: Option<String>| {
        div("setting-label gap-[10px] justify-between").child(div("").text(t(key))).when_some(error, |el, error| el.child(div("error-text").text(error)))
    };
    let field = |index: usize, key: &str| div("flex shrink-0 flex-col").child(name(key, conflict(app, window, index))).child(key_field(window, settings, index, "w-full"));
    let screenshot = div("disabled flex shrink-0 flex-col").child(name("hot-key-screenshot-label", None)).child(locked(window, "hotKeyScreenshot", "w-full"));
    div("setting-page gap-[5px]")
        .child(field(1, "hot-key-open-main-window-label"))
        .child(screenshot)
        .child(field(2, "hot-key-increase-volume-label"))
        .child(field(3, "hot-key-decrease-volume-label"))
        .child(field(4, "hot-key-toggle-speaker-label"))
        .child(field(5, "hot-key-toggle-microphone-label"))
        .child(div("button disabled min-w-[130px] h-[26px]! px-[20px] mt-[10px]").text(t("restore-default-setting")))
}

/// What to say below or beside the field that waits for a key, when another one has the key that was pressed.
fn conflict(app: &App, window: &Window, index: usize) -> Option<String> {
    let key = app.inputs.get(&window.key("conflict"));
    (window.get("listening") == index as i64 + 1 && !key.is_empty()).then(|| tf("set-hotkey-error", &[key]))
}

/// A field that takes the next key the user presses; `window.get("listening")` is its place in [`HOT_KEYS`] plus 1.
fn key_field(window: &Window, settings: &Settings, index: usize, classes: &'static str) -> El {
    let place = index as i64 + 1;
    let is_listening = window.get("listening") == place;
    let key = settings.text(HOT_KEYS[index].0);
    let shown = if is_listening { format!("> {key} <") } else { key.to_owned() };
    div("field flex items-center cursor-text")
        .class(classes)
        .class_if(window.get("focused") == place, "frame-source-[ctrl/edit_focus_bg.png]")
        .text(shown)
        .click(move |app, _| {
            let conflict = app.win().key("conflict");
            app.win().set("listening", place);
            app.win().set("focused", place);
            app.inputs.set(conflict, "");
        })
        .when(window.get("focused") == place, |el| {
            el.outside(|app, _| {
                app.win().set("listening", 0);
                app.win().set("focused", 0);
            })
        })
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

fn files(window: &Window, settings: &Settings) -> El {
    let line = || div("flex gap-[10px] w-[392px] h-[24px]");
    let choose = div("button").text(t("change-folder")).click(|app, _| {
        let Draft::Settings(settings) = &app.win().draft else { return };
        let Some(folder) = rfd::FileDialog::new().set_directory(settings.text("recordSavePath")).pick_folder() else { return };
        let (key, folder) = (app.win().key("recordSavePath"), folder.to_string_lossy().into_owned());
        change(app, |settings| settings.set_text("recordSavePath", &folder));
        app.inputs.set(key, folder);
    });
    div("setting-page gap-[15px] pt-[30px]!")
        .child(
            div("flex shrink-0 flex-col gap-[4px]")
                .child(label("record-save-path"))
                .child(line().child(locked(window, "recordSavePath", "flex-1 min-w-0")).child(choose)),
        )
        .child(
            div("disabled flex shrink-0 flex-col gap-[4px]")
                .child(label("screenshot-save-path"))
                .child(line().child(locked(window, "screenshotSavePath", "flex-1 min-w-0")).child(div("button").text(t("change-folder")))),
        )
        .child(div("flex shrink-0 flex-col gap-[4px]").child(label("record-format")).child(select(
            "",
            vec!["WAV".into(), "MP3".into()],
            settings.get("recordFormat") as usize,
            |app, index| change(app, |settings| settings.set("recordFormat", index as i64)),
        )))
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
    const WIDTHS: [&str; 3] = ["flex-1 min-w-0", "shrink-0 w-[80px]", "shrink-0 w-[100px]"];
    let head = |index: usize, key: &str| {
        div("flex items-center px-[10px] whitespace-nowrap bg-setting-table-header border-b border-b-setting-line").class(WIDTHS[index]).class_if(index < 2, "border-r border-r-setting-line").text(t(key))
    };
    let cell = |index: usize| div("flex items-center px-[10px]").class(WIDTHS[index]);
    let is_silent = settings.is("disableAllSoundEffect");
    let table = div("flex shrink-0 flex-col w-[397px] h-[236px] mt-[10px] border border-setting-line")
        .child(
            div("flex shrink-0 h-[30px]")
                .child(head(0, "sound-effect-type-label"))
                .child(head(1, "sound-effect-preview-label"))
                .child(head(2, "sound-effect-status-label")),
        )
        .children(Sound::ALL.into_iter().zip(LABELS).map(|(sound, key)| {
            let name = sound.setting();
            let is_on = settings.is(name) && !is_silent;
            div("flex shrink-0 h-[25px]")
                .child(cell(0).text(t(key)))
                .child(
                    cell(1).child(
                        div("w-[17px] h-[17px] cursor-pointer bg-[url('/playback.png')] bg-no-repeat bg-position-[0_0] bg-cover hover:bg-position-[-17px_0] active:bg-position-[-34px_0]")
                            .click(move |app, _| app.player.play(sound, app.settings.text("outputAudioDevice"))),
                    ),
                )
                .child(
                    cell(2)
                        .class("whitespace-nowrap cursor-pointer")
                        .child(div("").class_if(!is_on, "disabled").text(t(if is_on { "enable" } else { "disable" })))
                        .click(move |app, _| change(app, |settings| settings.toggle(name))),
                )
        }));
    let own_sound = div("disabled flex shrink-0 gap-[12px] w-[387px] mt-[20px]")
        .child(div("field flex-1 min-w-0"))
        .child(div("button min-w-[96px]").text(t("change-folder")));
    div("setting-page").child(switch(settings, "disableAllSoundEffect", "disable-all-sound-effect-label")).child(
        div("flex shrink-0 flex-col pl-[10px]").child(title("sound-effect-setting")).child(label("sound-effect-setting-description")).child(table).child(own_sound),
    )
}

fn updates(window: &Window, settings: &Settings) -> El {
    let channels = vec![t("update-channel-latest-label"), t("update-channel-dev-label")];
    div("setting-page").child(title("update-setting")).child(
        group()
            .child(switch(settings, "isAutoCheckForUpdatesEnabled", "auto-check-for-updates-label"))
            .child(label("update-channel-label").class("mt-[5px]"))
            .child(select("w-[280px]!", channels, settings.get("updateChannel") as usize, |app, index| change(app, |settings| settings.set("updateChannel", index as i64))))
            .child(label("update-check-interval-label").class("mt-[5px]"))
            .child(div("setting-row").child(number_of(window, "updateCheckInterval", "w-[60px]", 1..=600)).child(div("py-[3px]").text(t("minute"))))
            .child(div("button min-w-[100px] mt-[15px]").text(t("check-for-updates"))),
    )
}
