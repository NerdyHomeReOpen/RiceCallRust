//! Plays the short sounds of the App.

use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread,
    time::Duration,
};

use crate::voice::{
    Frame, Hardware,
    devices::{self, Line, RATE},
};

/// Volume of every sound.
const VOLUME: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    EnterChannel,
    LeaveChannel,
    StartSpeaking,
    StopSpeaking,
    DirectMessage,
    ChannelMessage,
}

impl Sound {
    pub const ALL: [Self; 6] = [Self::EnterChannel, Self::LeaveChannel, Self::StartSpeaking, Self::StopSpeaking, Self::DirectMessage, Self::ChannelMessage];

    /// The one that Main Service means.
    pub fn by_name(name: &str) -> Option<Self> {
        Some(match name {
            "enterVoiceChannel" => Self::EnterChannel,
            "leaveVoiceChannel" => Self::LeaveChannel,
            "startSpeaking" => Self::StartSpeaking,
            "stopSpeaking" => Self::StopSpeaking,
            "receiveDirectMessage" => Self::DirectMessage,
            "receiveChannelMessage" => Self::ChannelMessage,
            _ => return None,
        })
    }

    /// The setting that turns it on.
    pub fn setting(self) -> &'static str {
        match self {
            Self::EnterChannel => "isEnterVoiceChannelSoundEnabled",
            Self::LeaveChannel => "isLeaveVoiceChannelSoundEnabled",
            Self::StartSpeaking => "isStartSpeakingSoundEnabled",
            Self::StopSpeaking => "isStopSpeakingSoundEnabled",
            Self::DirectMessage => "isReceiveDirectMessageSoundEnabled",
            Self::ChannelMessage => "isReceiveChannelMessageSoundEnabled",
        }
    }

    fn file(self) -> &'static [u8] {
        match self {
            Self::EnterChannel => include_bytes!("../assets/sounds/JoinVoiceChannel.mp3"),
            Self::LeaveChannel => include_bytes!("../assets/sounds/LeaveVoiceChannel.mp3"),
            Self::StartSpeaking => include_bytes!("../assets/sounds/MicKeyDown.mp3"),
            Self::StopSpeaking => include_bytes!("../assets/sounds/MicKeyUp.mp3"),
            Self::DirectMessage => include_bytes!("../assets/sounds/ReceiveDirectMsg.mp3"),
            Self::ChannelMessage => include_bytes!("../assets/sounds/ReceiveChannelMsg.mp3"),
        }
    }
}

/// The moments of a sound; all files have as many per second as the devices get.
fn decode(sound: Sound) -> Vec<Frame> {
    let decoded = nanomp3::decode_all::<f32>(sound.file());
    debug_assert_eq!(decoded.sample_rate, RATE);
    let at_volume = |frame: Frame| frame.map(|side| side * VOLUME);
    match decoded.channels {
        Some(nanomp3::Channels::Mono) => decoded.samples.iter().map(|sample| at_volume([*sample; 2])).collect(),
        _ => decoded.samples.as_chunks().0.iter().copied().map(at_volume).collect(),
    }
}

/// Gives sounds to a thread of its own, which opens the speaker only while something plays.
/// The default one is silent.
#[derive(Default)]
pub struct Player {
    requests: Option<Sender<(Sound, String)>>,
}

impl Player {
    pub fn start() -> Self {
        let (sender, receiver) = channel();
        let thread = thread::Builder::new().name("sounds".into()).spawn(move || run(&receiver));
        Self { requests: thread.is_ok().then_some(sender) }
    }

    /// Plays on the device with the id `device`, or on the usual one when it is empty. A sound that still plays stops.
    pub fn play(&self, sound: Sound, device: &str) {
        if let Some(requests) = &self.requests {
            let _ = requests.send((sound, device.to_owned()));
        }
    }
}

fn run(requests: &Receiver<(Sound, String)>) {
    let mut next = requests.recv().ok();
    while let Some((sound, device)) = next {
        next = match open(sound, &device) {
            Ok((stream, length)) => {
                // A little longer than the sound, for what the device still has to play.
                let request = requests.recv_timeout(length + Duration::from_millis(300));
                drop(stream);
                match request {
                    Ok(request) => Some(request),
                    Err(RecvTimeoutError::Timeout) => requests.recv().ok(),
                    Err(RecvTimeoutError::Disconnected) => None,
                }
            }
            Err(error) => {
                eprintln!("{sound:?} cannot be played: {error}");
                requests.recv().ok()
            }
        };
    }
}

fn open(sound: Sound, device: &str) -> Result<(Line, Duration), String> {
    let frames = decode(sound);
    let length = Duration::from_secs_f64(frames.len() as f64 / f64::from(RATE));
    Ok((play(frames, device, || {})?, length))
}

/// `on_end` runs once, when the device has taken the last moment.
fn play(frames: Vec<Frame>, device: &str, mut on_end: impl FnMut() + Send + 'static) -> Result<Line, String> {
    let mut frames = frames.into_iter();
    let mut is_over = false;
    devices::play(&Hardware::Computer, device, move |out| {
        for place in out {
            *place = frames.next().unwrap_or_default();
        }
        if !is_over && frames.len() == 0 {
            is_over = true;
            on_end();
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_can_be_decoded() {
        for sound in Sound::ALL {
            let frames = decode(sound);
            assert!(frames.iter().any(|frame| frame[0].abs() > 0.01), "{sound:?} is silent");
            assert!(frames.len() > RATE as usize / 20, "{sound:?} is short: {}", frames.len());
        }
    }

    /// Makes no noise, but needs a speaker: `cargo test speaker -- --ignored`.
    #[test]
    #[ignore = "needs a sound card"]
    fn a_speaker_takes_all_moments() {
        let started = std::time::Instant::now();
        let (sender, receiver) = channel();
        let _line = play(vec![[0.0; 2]; RATE as usize / 4], "", move || sender.send(started.elapsed()).unwrap()).unwrap();
        let took = receiver.recv_timeout(Duration::from_secs(5)).expect("the sound ends");
        assert!(took < Duration::from_secs(2), "{took:?}");
        println!("a quarter of a second took {took:?} with opening the device");
    }
}
