//! What the user chose in the system settings.

use std::collections::BTreeMap;

/// Switches and numbers by the names the App uses in its store, with the App's defaults.
pub struct Settings(BTreeMap<&'static str, i64>);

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
        ];
        let numbers = [("statusAutoIdleMinutes", 10), ("fontSize", 13), ("micVolume", 100), ("speakerVolume", 100), ("voiceThreshold", 20)];
        Self(on.into_iter().map(|name| (name, 1)).chain(numbers).collect())
    }
}

impl Settings {
    pub fn get(&self, name: &str) -> i64 {
        self.0.get(name).copied().unwrap_or(0)
    }

    pub fn is(&self, name: &str) -> bool {
        self.get(name) != 0
    }

    pub fn set(&mut self, name: &'static str, value: i64) {
        self.0.insert(name, value);
    }

    pub fn toggle(&mut self, name: &'static str) {
        self.set(name, i64::from(!self.is(name)));
    }
}
