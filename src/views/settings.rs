//! What the user chose in the system settings.

use std::collections::BTreeMap;

/// Switches, numbers and texts by the names the App uses in its store, with the App's defaults.
#[derive(Clone, PartialEq)]
pub struct Settings {
    numbers: BTreeMap<&'static str, i64>,
    texts: BTreeMap<&'static str, String>,
}

impl Default for Settings {
    fn default() -> Self {
        let on = [
            "isVoiceActivated",
            "disableMessageHistory",
            "isEnterVoiceChannelSoundEnabled",
            "isLeaveVoiceChannelSoundEnabled",
            "isStartSpeakingSoundEnabled",
            "isStopSpeakingSoundEnabled",
            "isReceiveDirectMessageSoundEnabled",
            "isReceiveChannelMessageSoundEnabled",
            "isAutoCheckForUpdatesEnabled",
            "shareCurrentServer",
            "shareRecentServers",
            "shareJoinedServers",
            "shareFavoriteServers",
        ];
        let numbers = [
            ("statusAutoIdleMinutes", 10),
            ("fontSize", 13),
            ("micVolume", 100),
            ("speakerVolume", 100),
            ("voiceThreshold", 20),
            ("updateCheckInterval", 1),
        ];
        Self {
            numbers: on.into_iter().map(|name| (name, 1)).chain(numbers).collect(),
            texts: [("defaultSpeakingKey", "v".to_owned()), ("recordSavePath", documents())].into(),
        }
    }
}

impl Settings {
    pub fn get(&self, name: &str) -> i64 {
        self.numbers.get(name).copied().unwrap_or(0)
    }

    pub fn is(&self, name: &str) -> bool {
        self.get(name) != 0
    }

    pub fn set(&mut self, name: &'static str, value: i64) {
        self.numbers.insert(name, value);
    }

    pub fn toggle(&mut self, name: &'static str) {
        self.set(name, i64::from(!self.is(name)));
    }

    pub fn text(&self, name: &str) -> &str {
        self.texts.get(name).map_or("", String::as_str)
    }

    pub fn set_text(&mut self, name: &'static str, value: &str) {
        self.texts.insert(name, value.to_owned());
    }
}

/// The user's folder for documents.
fn documents() -> String {
    let home = std::env::home_dir().unwrap_or_default();
    home.join("Documents").to_string_lossy().into_owned()
}
