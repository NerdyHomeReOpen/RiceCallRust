//! The right side of the voice-group page: announcement, messages, message field and the controls for voice.

use super::{
    emoji::{self, Tools},
    markdown,
    menu::{self, Items, Menu, item, separator},
    messages,
    server::{has_three_columns, sidebar_width},
    widgets::{threshold_bar, volume_slider},
};
use crate::{
    app::{App, Window},
    data::{VoiceMode, permission::*, time},
    dom::{El, Event, div, textarea},
    i18n::{t, tf},
    popups::Popup,
    text::rich,
};

pub fn view(app: &App, window: &Window) -> El {
    div("flex flex-1 flex-col min-w-[480px] min-h-0").child(center(app, window)).child(toolbar(app, window))
}

// ---------------------------------------------------------------------------------------------------------------------
// Announcement and messages
// ---------------------------------------------------------------------------------------------------------------------

const ANNOUNCEMENT_HEIGHT: f32 = 165.0;

fn center(app: &App, window: &Window) -> El {
    let has_announcement = !window.is("announcement-hidden");
    let is_beside = has_three_columns(app);
    let channel = app.store.current_channel();
    let announcement = div("p-[10px] overflow-y-auto bg-background").key(("announcement", channel.id)).child(markdown::announcement(&channel.announcement)).menu(|app, event| {
        let items = Items::default().add(item("close-announcement", |app, _| app.win().set("announcement-hidden", 1))).build();
        app.win().menu = Some(Menu::at_pointer(event, items));
    });
    let left = sidebar_width(app, window);
    let height = match window.get("announcement-height") {
        0 => ANNOUNCEMENT_HEIGHT,
        height => height as f32,
    };
    let area = if is_beside {
        match window.get("announcement-width") {
            0 => announcement.class("w-full min-w-[200px] h-full"),
            width => announcement.class("shrink min-w-[200px] h-full").w(width as f32),
        }
    } else {
        announcement.class("w-full shrink min-h-[60px]").h(height)
    };
    let handle = if is_beside {
        div("resize-handle min-w-[2px] bg-channel-chat-border cursor-ew-resize").drag(move |app, event| {
            app.win().set("announcement-width", (event.pos.x - left).max(200.0) as i64);
        })
    } else {
        div("resize-handle-vertical shrink-0 min-h-[8px] bg-background border-t border-t-announcement-border cursor-ns-resize").drag(move |app, event| {
            app.win().set("announcement-height", (height + event.pos.y - event.rect.top()).max(60.0) as i64);
        })
    };
    // The button of the widget bar hangs over the first line when nothing is above it.
    let list = match (is_beside, has_announcement) {
        (true, _) => "",
        (false, true) => "pr-[8px] pl-[5px] pt-px",
        (false, false) => "pr-[8px] pl-[5px] pt-[18px]",
    };
    div("relative flex flex-1 min-h-0")
        .class(if is_beside { "flex-row" } else { "flex-col" })
        .when(has_announcement, |el| el.child(area).child(handle))
        .child(
            div("flex flex-[5] flex-col min-w-[250px] min-h-[200px] overflow-hidden")
                .class(if is_beside { "bg-channel-chat" } else { "bg-background" })
                .when(is_beside, |el| {
                    el.child(
                        div("flex shrink-0 gap-[3px] items-center h-[30px] pl-[3px] mt-[2px] text-[12px] text-text-channel-chat text-shadow-[0_1px_0_var(--text-shadow-light)]")
                            .child(div("w-[20px] h-[20px] bg-[url('/channel/icon_chnchat.png')]"))
                            .text(t("channel-chat")),
                    )
                })
                .child(
                    div("relative flex flex-col h-full min-h-0")
                        .child(
                            div("flex flex-1 flex-col min-h-0 overflow-y-scroll")
                                .class(list)
                                .keep_at_end(messages::LIST)
                                .child(messages::view(app.store.messages.iter(), true))
                                .child(div("shrink-0 min-h-[10px]"))
                                .menu(message_menu),
                        )
                        .children(window.unread.view(|app, _| app.win().unread.forget()).map(|el| el.class(if is_beside { "top-0" } else if has_announcement { "top-px" } else { "top-[18px]" }))),
                )
                .child(
                    // It grows with the text in it.
                    div("relative flex max-h-[50%] px-[10px] pb-[9px]")
                        .class(if is_beside { "min-h-[79px] pt-[10px]" } else { "min-h-[75px] pt-[5px]" })
                        .when(app.store.action_message.is_some(), |el| el.child(action_note(app)))
                        .child(message_box(app)),
                ),
        )
        .child(widget_button(app, window))
        .child(widget_bar(window, has_announcement))
}

fn message_menu(app: &mut App, event: &Event) {
    let is_hidden = app.win().is("announcement-hidden");
    let items = Items::default()
        .add_some(menu::copy_selected(app, messages::LIST))
        .add(separator())
        .add(item("clean-up-message", |app, _| {
            app.store.messages.clear();
            app.store.action_message = None;
        }))
        .add(item("channel-event", |app, _| app.open(Popup::ChannelEvent)))
        .add_if(is_hidden, item("open-announcement", |app, _| app.win().set("announcement-hidden", 0)))
        .build();
    app.win().menu = Some(Menu::at_pointer(event, items));
}

/// What the service said about the last thing the user did, over the message field.
fn action_note(app: &App) -> El {
    div("note-box absolute bottom-full left-0 flex w-full min-h-[32px] pt-[5px] pr-[2px] pl-[4px]")
        .child(div("flex flex-1 min-w-0").children(app.store.action_message.as_ref().map(|message| messages::view(std::iter::once(message), false))))
        .child(
            div("shrink-0 w-[15px] h-[15px] cursor-pointer bg-[url('/tapCloseBtn.png')] hover:bg-position-[-15px_0] active:bg-position-[-30px_0]")
                .click(|app, _| app.store.action_message = None),
        )
}

/// How many seconds the bar takes to come down.
const WIDGETS_SLIDE: f64 = 0.5;

fn open_widgets(app: &mut App, is_open: bool) {
    let now = (app.now * 1000.0) as i64;
    let window = app.win();
    if window.is("widgets") != is_open {
        window.set("widgets", i64::from(is_open));
        window.set("widgets-since", now);
    }
}

/// Lets the bar at the top right come down. Hidden once the open bar covers it, or its shadow would show beside the one of the bar.
fn widget_button(app: &App, window: &Window) -> El {
    let is_covered = window.is("widgets") && app.now >= window.get("widgets-since") as f64 / 1000.0 + WIDGETS_SLIDE;
    div("widget-bar absolute top-0 right-[13px] z-2 bg-card-background rounded-b-[5px]").class_if(is_covered, "invisible").child(
        // Without the first row of the picture, a grey line that would lie below the title bar.
        div("group/item flex pt-px cursor-pointer")
            .child(div("w-[20px] h-[15px] bg-[url('/channel/widgetBar_Stretch.png')] bg-position-[0_-1px] group-hover/item:bg-position-[-20px_-1px]"))
            .click(|app, _| open_widgets(app, true)),
    )
}

/// The bar itself, over the page or behind the title bar: announcement, show and other widgets.
fn widget_bar(window: &Window, has_announcement: bool) -> El {
    let is_open = window.is("widgets");
    let button = |picture: &'static str, label: &str, is_on: bool| {
        div("widget-bar-item group/item")
            .class_if(is_on, "selected")
            .child(div("w-[12px] h-[12px]").class(picture).class(if is_on { "bg-position-[-24px_0]" } else { "bg-position-[0_0]" }).class("group-hover/item:bg-position-[-12px_0]"))
            .text(t(label))
    };
    let line = || div("w-[2px] h-[16px] bg-[url('/channel/widgetbar_spliter.png')] bg-no-repeat");
    div("widget-bar absolute top-0 right-[13px] z-2 flex items-center min-w-[305px] bg-card-background rounded-b-[5px] transition-transform duration-500 ease-linear")
        .class(if is_open { "translate-y-[0%]" } else { "translate-y-[-130%]" })
        .child(button("bg-[url('/channel/widgetbar_bullet.png')]", "announcement", has_announcement).class("min-w-[100px]").click(|app, _| {
            app.win().toggle("announcement-hidden");
            open_widgets(app, false);
        }))
        .child(line())
        .child(button("bg-[url('/channel/widgetbar_rcshow.png')]", "send-flower", false))
        .child(line())
        .child(button("bg-[url('/channel/widgetbar_more.png')]", "more", false).click(|app, _| {
            open_widgets(app, false);
            app.open(Popup::ServerApp);
        }))
        // Escape closes what listens to a press beside it, so a closed bar must not.
        .when(is_open, |el| el.outside(|app, _| open_widgets(app, false)))
}

// ---------------------------------------------------------------------------------------------------------------------
// Message field
// ---------------------------------------------------------------------------------------------------------------------

/// Whether what stands in the message field can be sent now.
fn can_send(app: &App) -> bool {
    let chars = app.inputs.rich("message");
    !chars.is_empty() && rich::length(app.inputs.get("message")) <= app.store.text_max() && app.store.may_write(time::now())
}

fn send(app: &mut App) {
    if can_send(app) {
        let text = rich::to_html(&app.inputs.rich("message"));
        app.store.send_channel_message(&text);
        app.inputs.set("message", "");
    }
    app.inputs.focus("message");
}

fn message_box(app: &App) -> El {
    let length = rich::length(app.inputs.get("message"));
    let max = app.store.text_max();
    div("message-box group/box")
        .class_if(length > max, "invalid")
        .child(emoji::opens(
            div("shrink-0 w-[26px] h-[26px] pt-[4px] pl-[5px] cursor-pointer before:w-[18px] before:h-[18px] before:bg-[url('/channel/FaceButton.png')] hover:before:bg-position-[-18px_0] active:before:bg-position-[-36px_0]"),
            true,
            Tools::Font,
            "message",
        ))
        .child(textarea("message", "flex-1 h-full py-[5px] leading-[1.5] break-all").styled().enter(|app, _| send(app)))
        // Its place stays free while it is hidden, so that the lines of a text do not change with the focus.
        .child(send_button(can_send(app)).class("invisible mt-[3px] group-focus-within/box:visible").click(|app, _| send(app)))
        .when(length + 100 >= max, |el| el.child(div("absolute right-[5px] bottom-[3px] text-[12px] text-text-color-senary").text(format!("{length}/{max}"))))
}

/// The button beside a text box that sends what Enter sends.
pub fn send_button(can_send: bool) -> El {
    div("shrink-0 w-[50px] h-[34px] cursor-pointer bg-[url('/im/icon_enter.png')] bg-no-repeat bg-position-[0_0] hover:bg-position-[-50px_0] active:bg-position-[-100px_0]")
        .class_if(!can_send, "opacity-50 bg-position-[0_0]!")
        .title(t("send"))
}

// ---------------------------------------------------------------------------------------------------------------------
// Controls at the bottom
// ---------------------------------------------------------------------------------------------------------------------

/// The small triangle that shows that there is a menu.
const ARROW: &str = "w-[9px] h-[7px] bg-[url('/channel/triangle.png')]";

/// In a window that is not wider than this the controls stand closer together.
const NARROW: f32 = 850.0;

fn toolbar(app: &App, window: &Window) -> El {
    let is_moderator = app.store.level_in(app.store.channel) >= CHANNEL_MOD;
    let is_mixing = app.mixing_in.is_some();
    let recording = app.recording_since.map(|since| time::duration((app.now - since) as i64));
    let recorder = if recording.is_some() {
        "before:bg-[url('/channel/recorder_bg.png')] after:bg-position-[-18px_0]"
    } else {
        "after:bg-position-[0_0]"
    };
    // The time of a recording needs the space between the buttons in a narrow window.
    let is_tight = recording.is_some() && app.main_size.x <= NARROW;
    // Its empty space on the left gives way first in a narrow window, then the microphone button.
    div("flex shrink-0 items-center w-full h-[55px] pt-[5px] pr-[5px] pb-[2px] pl-[8px] frame-[channel/chn_toolbar_bg.png,0_10_0_0_fill]")
        .child(div("flex flex-[1_1000_120px] min-w-min").when(is_moderator, |el| el.child(voice_mode_button(app, window))))
        .child(mic_button(app))
        .child(
            div("flex flex-[1_0_195px] items-center justify-end min-w-max")
                .child(
                    div("flex gap-[5px] items-center h-[24px] px-[5px] text-text-color-quaternary whitespace-nowrap cursor-pointer")
                        .child(div("w-[18px] h-[18px] bg-[url('/channel/music_bkg.png')]").bg_pos(if is_mixing { -18.0 * mixing_step(app.now) as f32 } else { 0.0 }, 0.0))
                        .text(t("mixing"))
                        .title(t(if is_mixing { "mixing-on" } else { "mixing-off" }))
                        .click(|app, _| app.toggle_mixing()),
                )
                .child(div("w-[2px] h-[20px] mr-[9px] ml-px bg-[url('/channel/icon_v_split.png')] bg-no-repeat").class_if(is_tight, "mr-[4px]"))
                .child(
                    div("relative flex items-center")
                        .child(volume(app, "micVolume", MICROPHONE, "bottom-0"))
                        .child(
                            div("relative ml-px")
                                .child(
                                    div("group/arrow relative w-[11px] h-[24px] cursor-pointer")
                                        .child(div("absolute top-[9px] left-px group-hover/arrow:bg-position-[-9px_0] group-active/arrow:bg-position-[-18px_0]").class(ARROW))
                                        .click(|app, _| app.win().toggle("mic-mode")),
                                )
                                .when(window.is("mic-mode"), |el| el.child(mic_mode_menu(app))),
                        ),
                )
                .child(div("ml-[11px]").class_if(is_tight, "ml-[4px]").child(volume(app, "speakerVolume", SPEAKER, "-bottom-[2px]")))
                .child(
                    div("flex items-center mr-[12px] ml-[15px]")
                        .class_if(is_tight, "mr-[3px] ml-[3px]")
                        .child(
                            div("relative w-[30px] h-[28px] cursor-pointer before:absolute before:top-0 before:left-px before:w-[28px] before:h-[28px] after:absolute after:top-[5px] after:left-[6px] after:w-[18px] after:h-[18px] after:bg-[url('/channel/recorder.png')]")
                                .class(recorder)
                                .click(|app, _| app.toggle_recording()),
                        )
                        .children(recording.map(|time| div("text-text-color-quaternary").text(time))),
                ),
        )
}

/// The bars beside "mixing" rise and fall once a second: which of the pictures 1 to 14 shows now.
fn mixing_step(now: f64) -> u32 {
    let step = (now.fract() / MIXING_FRAME).round() as u32;
    if step <= 13 { 1 + step } else { 27_u32.saturating_sub(step).max(1) }
}

pub const MIXING_FRAME: f64 = 0.038;

/// The page of the settings with the microphone.
const VOICE_SETTINGS: i64 = 2;

const FLOATING_BOX: &str = "floating flex flex-col whitespace-nowrap cursor-default bg-card-background outline-floating-border rounded-[2px]";

fn voice_mode_button(app: &App, window: &Window) -> El {
    div("relative")
        .child(
            div("group/mode flex gap-[10px] items-center min-h-[30px] px-[10px] leading-[15px] whitespace-nowrap text-text-toolbar cursor-pointer hover:text-text-color-secondary")
                .text(t(app.store.current_channel().voice_mode.key()))
                .child(div("shrink-0 group-hover/mode:bg-position-[-9px_0] group-active/mode:bg-position-[-18px_0]").class(ARROW))
                .click(|app, _| app.win().toggle("voice-mode")),
        )
        .when(window.is("voice-mode"), |el| {
            el.child(div("absolute bottom-full left-0 z-10000 pb-[8px]").child(voice_mode_menu(app)).outside(|app, _| {
                app.win().set("voice-mode", 0);
                app.switching = None;
            }))
        })
}

/// Who may speak in the channel, and the rules of the queue.
fn voice_mode_menu(app: &App) -> El {
    let channel = app.store.current_channel();
    let id = channel.id;
    let channel_mode = channel.voice_mode;
    let is_queue = channel_mode == VoiceMode::Queue;
    // Until the service answers.
    let is_switching = app.switching == Some((id, channel_mode));
    let choice = |mode: VoiceMode| {
        let is_chosen = channel.voice_mode == mode;
        let picture = div("radio mr-[5px] bg-[url('/channel/icon_radiobox_styleview.png')]!").class_if(is_chosen, "checked");
        div("flex shrink-0 items-center h-[26px] pr-[10px] cursor-pointer hover:text-text-color-secondary hover:bg-voice-mode-selected")
            .class(if is_chosen { "text-text-color-secondary bg-voice-mode-selected" } else { "text-floating-note" })
            .child(picture)
            .text(t(mode.key()))
            .when(!is_chosen, |el| {
                el.click(move |app, _| {
                    app.store.change_channel(id, |channel| channel.voice_mode = mode);
                    app.switching = Some((id, channel_mode));
                })
            })
    };
    let button = |label: &str, is_on: bool, act: fn(&mut App)| {
        div("button min-w-0 h-[24px] px-[14px]").class_if(is_on, "pressed").text(t(label)).when(is_queue, |el| el.click(move |app, _| act(app)))
    };
    let modes = [VoiceMode::Free, VoiceMode::Admin, VoiceMode::Queue].map(choice);
    let content = div("flex flex-col gap-px px-px pt-[6px]").class_if(is_switching, "pointer-events-none").children(modes).child(
        div("flex shrink-0 gap-[5px] pr-[10px] pl-[24px] mt-[5px]")
            .class_if(!is_queue, "disabled")
            .child(button("forbid-queue", channel.forbid_queue, |app| {
                let id = app.store.channel;
                app.store.change_channel(id, |channel| channel.forbid_queue = !channel.forbid_queue);
            }))
            .child(button("control-queue", app.store.is_queue_controlled, |app| app.store.control_queue())),
    );
    div(FLOATING_BOX).class("relative min-w-[210px] h-[136px]").child(content).when(is_switching, |el| {
        let picture = div("absolute top-[5px] left-[140px] w-[16px] h-[16px] bg-[url('/loading_small.gif')]");
        el.child(div("absolute inset-0 bg-card-background/60").child(picture))
    })
}

fn mic_button(app: &App) -> El {
    let channel = app.store.current_channel();
    let place = app.store.queue_position();
    let is_taken = place == Some(0);
    let is_queuing = place.is_some_and(|place| place > 0);
    let is_moderator = app.store.level_in(channel.id) >= CHANNEL_MOD;
    let has_menu = channel.voice_mode == VoiceMode::Queue && (is_moderator || place.is_some());
    let (kind, arrow, label) = if is_taken {
        ("speaking", "bg-position-[-22px_0]", t("mic-taken"))
    } else if is_queuing {
        ("queuing", "bg-position-[-11px_0]", t("mic-queued"))
    } else {
        ("menu", "bg-position-[0_0]", t("take-mic"))
    };
    let is_forbidden = app.store.member(app.store.user.id).is_some_and(|member| member.is_voice_muted);
    let is_held_back = app.store.is_held_back();
    let icon = div("shrink-0 w-[24px] h-[30px] bg-no-repeat");
    let icon = if is_forbidden || is_held_back {
        icon.class("bg-[url('/channel/icon_mic_state.png')] bg-position-[-72px_0]")
    } else if is_taken {
        // The picture rises with the voice.
        icon.class("bg-[url('/channel/icon_speaking_vol.png')]").bg_pos(-24.0 * app.voice.step() as f32, 0.0)
    } else {
        icon.class("bg-[url('/channel/icon_mic_state.png')]").class_if(is_queuing, "bg-position-[-24px_0]")
    };
    let hint = match place {
        None => String::new(),
        Some(place) if place > 0 => tf("in-queue-position", &[&place.to_string()]),
        _ if is_forbidden => t("mic-forbidden"),
        _ if is_held_back => t("mic-controlled"),
        _ if !app.settings.is("isVoiceActivated") && !app.is_speaking_key_pressed => tf("press-key-to-speak", &[app.settings.text("defaultSpeakingKey")]),
        _ if app.mixing_in.is_some() => t("speaking-with-mix"),
        _ if app.settings.get("micVolume") == 0 => t("mic-muted"),
        _ => t("speaking"),
    };
    let look = match place {
        Some(0) => "text-[14px] text-status-mic-taken",
        Some(_) => "text-[14px] text-status-mic-queuing",
        // A long text, as in Spanish, only fits in the smaller size.
        None if label.chars().count() > 24 => "text-[13px] leading-[15px] font-bold text-status-mic-idle",
        None => "text-[18px] leading-[20px] font-bold text-status-mic-idle",
    };
    // A long text, as in Russian, needs the space beside it in a narrow window.
    let is_narrow = app.main_size.x <= NARROW;
    div("mic-button font-choice-1")
        .class_if(is_narrow, "gap-[2px]")
        .class_if(has_menu || place.is_some(), kind)
        .child(icon)
        .child(div("flex-1 min-w-[94px] text-center").class_if(is_narrow, "min-w-[110px]").child(div(look).text(label)).when(!hint.is_empty(), |el| el.child(div("text-[12px] text-text-muted").text(hint))))
        // It keeps its place when it is not shown, so that the text stays where it is in every mode.
        .child(div("shrink-0 w-[11px] h-[7px]").class(arrow).class_if(has_menu, "bg-[url('/channel/icon_mic_triangle.png')]"))
        .click(move |app, event| {
            if !has_menu {
                app.store.toggle_mic();
                return;
            }
            let items = if place.is_some() {
                vec![item("untake-mic", |app, _| app.store.toggle_mic())]
            } else {
                vec![
                    item("take-mic-in-queue", |app, _| app.store.toggle_mic()),
                    separator(),
                    item("take-mic-directly", |app, _| app.store.take_mic_directly()),
                ]
            };
            app.win().menu = Some(Menu::mic(event, items));
        })
}

/// The picture of the microphone or the speaker, and beside it the same one with a line through it.
struct Icon {
    normal: &'static str,
    muted: &'static str,
}

const MICROPHONE: Icon = Icon {
    normal: "absolute top-px left-[2px] w-[16px] h-[18px] bg-[url('/channel/Mic.png')]",
    muted: "absolute top-px left-[2px] w-[16px] h-[18px] bg-[url('/channel/Mic.png')] bg-position-[-16px_0]",
};
const SPEAKER: Icon = Icon {
    normal: "absolute top-px left-px w-[18px] h-[18px] bg-[url('/channel/speaker.png')]",
    muted: "absolute top-px left-px w-[18px] h-[18px] bg-[url('/channel/speaker.png')] bg-position-[-18px_0]",
};

/// A microphone or speaker whose volume opens over it while the pointer is there.
fn volume(app: &App, setting: &'static str, icon: Icon, place: &'static str) -> El {
    let value = app.settings.get(setting) as f32 / 100.0;
    let picture = || {
        div("relative w-[20px] h-[20px] cursor-pointer").child(div(icon.normal)).when(value == 0.0, |el| el.child(div(icon.muted)))
    };
    div("group/volume relative").child(picture()).child(
        div("volume-box absolute -left-[4px] z-10000 hidden flex-col items-center justify-between w-[28px] h-[136px] pt-[4px] pb-[2px] group-hover/volume:flex")
            .class(place)
            .child(volume_slider(value, move |app, share| app.settings.set(setting, (share * 100.0).round() as i64)))
            .child(picture().click(move |app, _| app.toggle_muted(setting)).wheel(move |app, steps| {
                let volume = app.settings.get(setting) + 4 * i64::from(steps);
                app.settings.set(setting, volume.clamp(0, 100));
                app.save_soon();
            })),
    )
}

/// Push-to-talk or voice activation, over the arrow beside the microphone.
fn mic_mode_menu(app: &App) -> El {
    let is_auto = app.settings.is("isVoiceActivated");
    let choice = |is_on: bool, value: i64, label: &str, room: &'static str| {
        div("group flex gap-[5px] items-center cursor-pointer")
            .class(room)
            .class(if is_on { "text-text-color-secondary" } else { "text-floating-note" })
            .child(div("radio").class_if(is_on, "checked"))
            .text(t(label))
            .click(move |app: &mut App, _: &Event| app.settings.set("isVoiceActivated", value))
    };
    let line = || div("shrink-0 h-px mr-[30px] ml-[25px] bg-mic-mode-line");
    div(FLOATING_BOX)
        .class("absolute right-0 bottom-full z-10000 min-w-[240px] h-[180px] pt-[5px]")
        .child(
            div("flex shrink-0 items-center h-[20px] px-[13px] text-text-color-quinary")
                .text(t("current-speaking-mode"))
                .child(div("w-px h-[10px] ml-auto bg-[url('/channel/spliter.png')] bg-center"))
                .child(
                    div("flex gap-[2px] items-center pl-[4px] text-floating-note cursor-pointer before:w-[12px] before:h-[12px] before:bg-[url('/channel/defSetting.png')] hover:text-text-color-secondary hover:before:bg-position-[-12px_0] active:before:bg-position-[-24px_0]")
                        .text(t("mic-mode-default"))
                        .click(|app, _| {
                            app.win().set("mic-mode", 0);
                            app.open_at(Popup::SystemSetting, VOICE_SETTINGS);
                        }),
                ),
        )
        .child(
            div("flex shrink-0 items-center h-[20px] px-[10px] mt-[6px]")
                .child(choice(!is_auto, 0, "default-speaking-mode-key-label", "min-w-[80px] pr-[5px]"))
                .when(!is_auto, |el| el.child(div("field flex items-center w-[120px] h-[20px] px-[5px]").text(app.settings.text("defaultSpeakingKey")))),
        )
        .child(
            div("flex shrink-0 items-center h-[20px] px-[10px] mt-[15px]").child(choice(is_auto, 1, "mic-mode-auto", "min-w-[75px] pr-[8px]")).when(is_auto, |el| {
                let (threshold, loudness) = (app.settings.get("voiceThreshold") as f32 / 100.0, app.voice.percent() as f32 / 100.0);
                el.child(threshold_bar(threshold.clamp(0.0, 1.0), loudness, |app, share| app.settings.set("voiceThreshold", (share * 100.0).round() as i64)))
            }),
        )
        .child(line().class("mt-[5px]"))
        .child(div("flex shrink-0 items-center h-[20px] pl-[13px] mt-[4px] text-text-color-quinary").text(t("audio-effect")))
        // The reverb and the voice test do not exist yet.
        .child(div("flex shrink-0 gap-[5px] items-center h-[27px] pr-[10px] pl-[14px] disabled").child(div("check")).text(t("mix-effect-label")))
        .child(line())
        .child(div("flex shrink-0 items-center self-end h-[33px] pr-[14px] pl-[10px] disabled").text(t("voice-test")))
        .outside(|app, _| app.win().set("mic-mode", 0))
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, Pos2, RawInput, Rect, Shape, vec2};

    use super::*;

    /// How far the time of a recording is from the right edge of a window as wide as this.
    fn beside_the_time(width: f32) -> f32 {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.enter_server(1);
        app.recording_since = Some(0.0);
        app.main_size = vec2(width, 640.0);
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, app.main_size)), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| app.show(ui, 0));
        output.textures_delta.clear();
        let ends = output.shapes.iter().filter_map(|shape| match &shape.shape {
            Shape::Text(text) if text.pos.y > 640.0 - 55.0 => Some(text.pos.x + text.galley.rect.right()),
            _ => None,
        });
        width - ends.fold(0.0, f32::max)
    }

    /// The page of a voice group; `events` happen one after the other.
    fn page(app: &mut App, ctx: &Context, events: Vec<eframe::egui::Event>) -> Vec<Shape> {
        app.main_size = vec2(1080.0, 720.0);
        let mut shapes = Vec::new();
        for event in events.into_iter().map(Some).chain([None]) {
            app.now += 0.1;
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, app.main_size)), time: Some(app.now), events: event.into_iter().collect(), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.show(ui, 0));
            output.textures_delta.clear();
            shapes = output.shapes.into_iter().map(|shape| shape.shape).collect();
        }
        shapes
    }

    /// Where a text stands.
    fn place_of(shapes: &[Shape], wanted: &str) -> Option<Rect> {
        shapes.iter().find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == wanted => Some(text.galley.rect.translate(text.pos.to_vec2())),
            _ => None,
        })
    }

    #[test]
    fn the_wheel_changes_the_volume_only_on_the_lower_picture() {
        use eframe::egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.enter_server(1);
        app.settings.set("speakerVolume", 50);
        let shapes = page(&mut app, &ctx, vec![]);
        let label = place_of(&shapes, &t("mixing")).expect("the toolbar");
        // The two pictures stand right of the text and the line behind it. The box with the slider opens over the speaker.
        let wheel = |up: f32| Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, up), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE };
        let speaker = Pos2::new(label.right() + 5.0 + 12.0 + 32.0 + 11.0 + 10.0, 720.0 - 27.0);
        page(&mut app, &ctx, vec![Event::PointerMoved(speaker), Event::PointerMoved(speaker + vec2(1.0, 0.0)), wheel(1.0)]);
        assert_eq!(app.settings.get("speakerVolume"), 54);
        page(&mut app, &ctx, vec![wheel(-1.0), wheel(-30.0)]);
        assert_eq!(app.settings.get("speakerVolume"), 46, "a fast turn is one step, too");
        page(&mut app, &ctx, vec![Event::PointerMoved(speaker - vec2(0.0, 60.0)), wheel(1.0)]);
        assert_eq!(app.settings.get("speakerVolume"), 46, "not on the slider");
    }

    #[test]
    fn the_menu_waits_until_the_service_has_changed_the_mode() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.store = crate::data::live::tests::session();
        let channel = app.store.channel;
        app.store.receive("channelUpdate", &[serde_json::json!({ "channelId": "c1", "serverId": "s", "update": { "voiceMode": "free" } })]);
        let waits = |app: &App| app.switching == Some((app.store.channel, app.store.current_channel().voice_mode));
        app.store.change_channel(channel, |channel| channel.voice_mode = VoiceMode::Queue);
        app.switching = Some((channel, VoiceMode::Free));
        assert!(waits(&app));
        app.store.receive("channelUpdate", &[serde_json::json!({ "channelId": "c1", "serverId": "s", "update": { "voiceMode": "queue" } })]);
        assert!(!waits(&app));
    }

    #[test]
    fn the_bars_beside_mixing_rise_and_fall() {
        assert_eq!([0.0, 0.01, 0.03, 0.494, 0.532, 0.98].map(|now| mixing_step(5.0 + now)), [1, 1, 2, 14, 13, 1]);
    }

    #[test]
    fn the_message_field_grows_with_its_text() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.enter_server(1);
        let mut end_of_messages = |text: &str| {
            app.inputs.set("message", text);
            // It takes its new height in the frame after the one that measured the text.
            page(&mut app, &ctx, vec![]);
            let shapes = page(&mut app, &ctx, vec![]);
            let first = text.lines().next().unwrap_or_default().to_owned();
            shapes.iter().filter_map(|shape| match shape { Shape::Text(text) if !first.is_empty() && text.galley.text().starts_with(&first) => Some(text.pos.y), _ => None }).next_back()
        };
        let (short, long) = (end_of_messages("one line").unwrap(), end_of_messages(&["a line"; 12].join("\n")).unwrap());
        assert!(short - long > 60.0, "{short} {long}");
    }

    #[test]
    fn the_time_of_a_recording_gets_more_room_in_a_narrow_window() {
        // The toolbar itself has 5 pixels at its end.
        assert_eq!([851.0, 850.0].map(|width| beside_the_time(width).round()), [17.0, 8.0]);
    }
}
