//! What happens without a click on a screen: hot keys, and the status after a while without the mouse.

use std::{fs::File, path::Path};

use eframe::egui::{Context, Event, Key, Modifiers};

use crate::{
    app::App,
    audio::Sound,
    data::{Id, Status, time},
    popups::{DialogKind, Popup},
    voice::{Dials, Wanted},
};

/// One press of the volume keys, in percent.
const VOLUME_STEP: i64 = 4;

/// The volume after a mute when the one before is not known.
const VOLUME_AFTER_MUTE: i64 = 50;

/// Name of a key as the browser's `KeyboardEvent.key` gives it.
fn key_name(key: Key) -> String {
    let name = key.name();
    match key {
        Key::Minus => "-".to_owned(),
        Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight => format!("Arrow{}", name.trim_start_matches("Arrow")),
        _ if key.symbol_or_name().chars().count() == 1 && key.symbol_or_name().is_ascii() => key.symbol_or_name().to_lowercase(),
        _ => name.to_owned(),
    }
}

/// A key with what is held down with it, such as `Ctrl+Shift+m`.
pub fn combination(key: Key, modifiers: Modifiers) -> String {
    let held = [(modifiers.ctrl, "Ctrl+"), (modifiers.shift, "Shift+"), (modifiers.alt, "Alt+"), (modifiers.mac_cmd, "Cmd+")];
    held.into_iter().filter_map(|(is_down, name)| is_down.then_some(name)).chain([key_name(key).as_str()]).collect()
}

/// Reacts to the keys that were pressed in the main window. Like in the App, they do nothing while another program has the focus.
pub fn hot_keys(app: &mut App, ctx: &Context) {
    if app.screen.is_auth() {
        return;
    }
    let (keys, has_focus) = ctx.input(|i| {
        let key = |event: &Event| match event {
            Event::Key { key, pressed, repeat: false, modifiers, .. } => Some((*key, *pressed, *modifiers)),
            _ => None,
        };
        (i.events.iter().filter_map(key).collect::<Vec<_>>(), i.focused)
    });
    for (key, is_pressed, modifiers) in keys {
        let name = combination(key, modifiers);
        let is = |app: &App, setting: &str| app.settings.text(setting) == name;
        if is(app, "defaultSpeakingKey") {
            app.press_speaking_key(is_pressed);
        } else if !is_pressed {
            continue;
        } else if is(app, "hotKeyIncreaseVolume") {
            app.change_speaker_volume(VOLUME_STEP);
        } else if is(app, "hotKeyDecreaseVolume") {
            app.change_speaker_volume(-VOLUME_STEP);
        } else if is(app, "hotKeyToggleSpeaker") {
            app.toggle_muted("speakerVolume");
        } else if is(app, "hotKeyToggleMicrophone") {
            app.toggle_muted("micVolume");
        } else {
            continue;
        }
        ctx.request_repaint();
    }
    if !has_focus {
        app.press_speaking_key(false);
    }
}

impl App {
    pub fn play(&self, sound: Sound) {
        if !self.settings.is("disableAllSoundEffect") && self.settings.is(sound.setting()) {
            self.player.play(sound, self.settings.text("outputAudioDevice"));
        }
    }

    pub fn press_speaking_key(&mut self, is_pressed: bool) {
        let can_speak = !self.settings.is("isVoiceActivated") && self.store.queue_position() == Some(0);
        if self.is_speaking_key_pressed != is_pressed && (can_speak || !is_pressed) {
            self.is_speaking_key_pressed = is_pressed;
            self.play(if is_pressed { Sound::StartSpeaking } else { Sound::StopSpeaking });
        }
    }

    /// Turns a volume to 0, or back to what it was.
    pub fn toggle_muted(&mut self, volume: &str) {
        let before = format!("{volume}BeforeMute");
        let now = self.settings.get(volume);
        if now == 0 {
            let old = self.settings.get(&before);
            self.settings.set(volume, if old > 0 { old } else { VOLUME_AFTER_MUTE });
        } else {
            self.settings.set(&before, now);
            self.settings.set(volume, 0);
        }
        self.save_soon();
    }

    /// Tells the sound's threads how things should be.
    pub fn tell_voice(&mut self) {
        self.tell_break(self.voice.breaks());
        self.mixing_in = self.mixing_in.filter(|channel| *channel == self.store.channel && self.store.has_microphone());
        let settings = &self.settings;
        // The sound goes on while the user looks at another page.
        let has_channel = !self.screen.is_auth() && self.store.server.is_some();
        self.voice.want(Wanted {
            is_taken: has_channel && self.store.has_microphone(),
            microphone: settings.text("inputAudioDevice").to_owned(),
            speaker: settings.text("outputAudioDevice").to_owned(),
            has_echo_cancellation: settings.is("isEchoCancellationEnabled"),
            has_noise_cancellation: settings.is("isNoiseCancellationEnabled"),
            is_mixing: self.mixing_in.is_some(),
            bitrate: if has_channel { self.store.current_channel().bitrate } else { 64_000 },
        });
        // Amplified, the microphone is five times as loud.
        let full = if settings.is("isMicrophoneAmplificationEnabled") { 20.0 } else { 100.0 };
        self.voice.turn(Dials {
            microphone_volume: settings.get("micVolume") as f32 / full,
            speaker_volume: settings.get("speakerVolume") as f32 / 100.0,
            threshold: settings.get("voiceThreshold") as i32,
            is_open: settings.is("isVoiceActivated") || self.is_speaking_key_pressed,
            muted: self.muted.iter().map(|id| self.store.name_of(*id)).collect(),
        });
        if !has_channel && self.recording_since.is_some() {
            self.toggle_recording();
        }
    }

    /// Says that the others could not hear the user any more, and how often that has happened.
    fn tell_break(&mut self, breaks: u32) {
        if breaks > self.told_breaks {
            self.told_breaks = breaks;
            self.open(Popup::RtcDisconnect(breaks));
        }
    }

    /// Sends the sound of the computer, too, as long as the user has the microphone in this channel.
    pub fn toggle_mixing(&mut self) {
        self.mixing_in = if self.mixing_in.is_none() && self.store.has_microphone() { Some(self.store.channel) } else { None };
    }

    /// Begins a recording of the channel in the folder of the settings, or ends it.
    pub fn toggle_recording(&mut self) {
        if self.recording_since.take().is_some() {
            let _ = self.voice.record(None);
            return;
        }
        if self.voice.has_sound() {
            let folder = Path::new(self.settings.text("recordSavePath"));
            let name = format!("recording-{}.wav", time::date_and_clock(time::now()).replace([' ', ':'], "-"));
            let start = std::fs::create_dir_all(folder).and_then(|()| File::create_new(folder.join(name))).and_then(|file| self.voice.record(Some(file)));
            if let Err(error) = start {
                return self.open(Popup::dialog(DialogKind::Error, error.to_string()));
            }
        }
        self.recording_since = Some(self.now);
    }

    /// Whether somebody can be heard right now; the others only with a service.
    pub fn is_talking(&self, user: Id) -> bool {
        if user == self.store.user.id { self.voice.is_talking() } else { self.voice.hears(&self.store.name_of(user)) }
    }

    fn change_speaker_volume(&mut self, by: i64) {
        let volume = self.settings.get("speakerVolume") + by;
        self.settings.set("speakerVolume", volume.clamp(0, 100));
        self.save_soon();
    }

    /// The user chose a status. Everything but "online" stays, whether the mouse moves or not.
    pub fn choose_status(&mut self, status: Status) {
        self.is_status_chosen = status != Status::Online;
        self.is_idle = self.is_status_chosen;
        self.store.set_status(status);
    }

    /// Without a chosen status the user is online, and idle when the mouse rested long enough. A status from the last time ends with the login.
    pub fn watch_idle(&mut self, ctx: &Context) {
        if ctx.input(|i| i.events.iter().any(|event| matches!(event, Event::PointerMoved(_) | Event::MouseWheel { .. }))) {
            self.last_active = self.now;
            self.is_idle &= self.is_status_chosen;
        }
        if !self.settings.is("isStatusAutoIdleEnabled") {
            self.last_active = self.now;
        }
        if self.screen.is_auth() || self.store.user.id == 0 {
            return;
        }
        let left = self.settings.get("statusAutoIdleMinutes") as f64 * 60.0 - (self.now - self.last_active);
        if left <= 0.0 {
            self.is_idle = true;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.min(3600.0)));
        }
        // Only a change says something: the answer of the service takes a while.
        let now = Some((self.is_idle, self.is_status_chosen, self.store.user.status));
        if self.known_status != now {
            self.known_status = now;
            if !self.is_status_chosen {
                self.store.set_status(if self.is_idle { Status::Idle } else { Status::Online });
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Screen;

    #[test]
    fn every_break_of_the_voice_is_told_once() {
        let mut app = App::new(&Context::default());
        let told = |app: &App| app.popups().map(|(_, popup)| if let Popup::RtcDisconnect(count) = popup { *count } else { 0 }).collect::<Vec<_>>();
        app.tell_break(0);
        assert!(told(&app).is_empty());
        app.tell_break(1);
        app.tell_break(1);
        assert_eq!(told(&app), [1]);
        app.tell_break(2);
        assert_eq!(told(&app), [2], "in place of the first one");
    }

    #[test]
    fn keys_have_the_names_of_the_browser() {
        let shift = Modifiers { shift: true, ..Modifiers::NONE };
        let ctrl_alt = Modifiers { ctrl: true, alt: true, ..Modifiers::NONE };
        assert_eq!(combination(Key::V, Modifiers::NONE), "v");
        assert_eq!(combination(Key::M, shift), "Shift+m");
        assert_eq!(combination(Key::F1, Modifiers::NONE), "F1");
        assert_eq!(combination(Key::PageUp, ctrl_alt), "Ctrl+Alt+PageUp");
        assert_eq!(combination(Key::ArrowLeft, Modifiers::NONE), "ArrowLeft");
        assert_eq!(combination(Key::Minus, Modifiers::NONE), "-");
        assert_eq!(combination(Key::Num5, Modifiers::NONE), "5");
        assert_eq!(combination(Key::Space, Modifiers::NONE), "Space");
    }
    #[test]
    fn the_status_is_idle_while_the_mouse_rests() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.screen = Screen::Home;
        app.settings.set("isStatusAutoIdleEnabled", 1);
        app.settings.set("statusAutoIdleMinutes", 10);
        for (now, status) in [(0.0, Status::Online), (599.0, Status::Online), (601.0, Status::Idle)] {
            app.now = now;
            app.watch_idle(&ctx);
            assert_eq!(app.store.user.status, status, "after {now} s");
        }
        app.choose_status(Status::Dnd);
        app.now = 5000.0;
        app.watch_idle(&ctx);
        assert_eq!(app.store.user.status, Status::Dnd, "a chosen status stays");
        app.choose_status(Status::Online);
        app.last_active = app.now;
        app.watch_idle(&ctx);
        assert_eq!(app.store.user.status, Status::Online);
    }

    #[test]
    fn a_status_from_the_last_time_ends_and_the_service_is_told_once() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.store = crate::data::live::tests::session();
        app.screen = Screen::Home;
        app.store.receive("userUpdate", &[serde_json::json!({ "update": { "status": "dnd" } })]);
        let sent = |app: &App| app.store.live.as_ref().unwrap().link.sent.take();
        app.watch_idle(&ctx);
        app.watch_idle(&ctx);
        assert_eq!(sent(&app), [("editUser", vec![serde_json::json!({ "update": { "status": "online" } })])]);
        app.store.receive("userUpdate", &[serde_json::json!({ "update": { "status": "online" } })]);
        app.watch_idle(&ctx);
        assert!(sent(&app).is_empty());
    }

    #[test]
    fn the_speaking_key_needs_the_microphone() {
        let mut app = App::new(&Context::default());
        app.press_speaking_key(true);
        assert!(!app.is_speaking_key_pressed);
        app.store.queue.clear();
        app.store.toggle_mic();
        app.settings.set("isVoiceActivated", 0);
        app.press_speaking_key(true);
        assert!(app.is_speaking_key_pressed);
        app.settings.set("isVoiceActivated", 1);
        app.press_speaking_key(false);
        assert!(!app.is_speaking_key_pressed);
    }
    /// Takes the microphone of the made-up channel, which nobody else has.
    fn with_microphone() -> App {
        let mut app = App::new(&Context::default());
        app.screen = Screen::Server;
        app.store.queue.clear();
        app.store.toggle_mic();
        assert!(app.store.has_microphone());
        app
    }

    #[test]
    fn mixing_needs_the_microphone() {
        let mut app = App::new(&Context::default());
        app.store.queue.clear();
        app.toggle_mixing();
        assert!(app.mixing_in.is_none());
        let mut app = with_microphone();
        app.toggle_mixing();
        app.tell_voice();
        assert!(app.mixing_in.is_some());
        app.toggle_mixing();
        assert!(app.mixing_in.is_none());
    }

    #[test]
    fn mixing_ends_with_the_microphone_or_the_channel() {
        let mut app = with_microphone();
        app.toggle_mixing();
        app.store.toggle_mic();
        app.tell_voice();
        assert!(app.mixing_in.is_none());

        let mut app = with_microphone();
        app.toggle_mixing();
        app.store.channel += 1;
        app.tell_voice();
        assert!(app.mixing_in.is_none());
    }
}
