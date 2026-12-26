//! What the user chose in the system settings.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::storage;

/// Switches, numbers and texts by the names the App uses in its store, with the App's defaults.
#[derive(Clone, PartialEq)]
pub struct Settings {
    numbers: BTreeMap<String, i64>,
    texts: BTreeMap<String, String>,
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
            numbers: on.into_iter().map(|name| (name, 1)).chain(numbers).map(|(name, value)| (name.to_owned(), value)).collect(),
            texts: [("defaultSpeakingKey".to_owned(), "v".to_owned()), ("recordSavePath".to_owned(), documents())].into(),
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

    pub fn set(&mut self, name: &str, value: i64) {
        self.numbers.insert(name.to_owned(), value);
    }

    pub fn toggle(&mut self, name: &str) {
        self.set(name, i64::from(!self.is(name)));
    }

    pub fn text(&self, name: &str) -> &str {
        self.texts.get(name).map_or("", String::as_str)
    }

    pub fn set_text(&mut self, name: &str, value: &str) {
        self.texts.insert(name.to_owned(), value.to_owned());
    }

    pub fn to_json(&self) -> Value {
        json!({ "numbers": self.numbers, "texts": self.texts })
    }

    /// Takes over what `value` has; everything else keeps its default.
    pub fn read_json(&mut self, value: &Value) {
        for (name, number) in storage::entries(&value["numbers"]) {
            if let Some(number) = number.as_i64() {
                self.set(name, number);
            }
        }
        for (name, text) in storage::entries(&value["texts"]) {
            if let Some(text) = text.as_str() {
                self.set_text(name, text);
            }
        }
    }
}

/// The user's folder for documents.
fn documents() -> String {
    let home = std::env::home_dir().unwrap_or_default();
    home.join("Documents").to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_from_json() {
        let mut settings = Settings::default();
        settings.set("fontSize", 16);
        settings.set_text("font", "Georgia");
        let mut read = Settings::default();
        read.read_json(&settings.to_json());
        assert!(read == settings);
        read.read_json(&json!({ "numbers": { "fontSize": "big" }, "texts": 3 }));
        assert!(read == settings);
    }
}
