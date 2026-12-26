//! Plays the short sounds of the App.

use std::{
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Duration,
};

use cpal::{
    FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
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

/// Samples of the left and right side.
struct Clip {
    rate: u32,
    frames: Vec<[f32; 2]>,
}

impl Clip {
    fn decode(file: &[u8]) -> Self {
        let sound = nanomp3::decode_all::<f32>(file);
        let frames = match sound.channels {
            Some(nanomp3::Channels::Mono) => sound.samples.iter().map(|sample| [*sample; 2]).collect(),
            _ => sound.samples.as_chunks::<2>().0.to_vec(),
        };
        Self { rate: sound.sample_rate.max(1), frames }
    }

    /// The same sound for a device that runs at `rate`.
    fn at_rate(self, rate: u32) -> Self {
        if rate == self.rate || self.frames.is_empty() {
            return self;
        }
        let step = f64::from(self.rate) / f64::from(rate);
        let last = self.frames.len() - 1;
        let count = (self.frames.len() as f64 / step) as usize;
        let frames = (0..count)
            .map(|index| {
                let place = index as f64 * step;
                let (before, part) = (place as usize, place.fract() as f32);
                let (a, b) = (self.frames[before.min(last)], self.frames[(before + 1).min(last)]);
                [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]
            })
            .collect();
        Self { rate, frames }
    }

    fn length(&self) -> Duration {
        Duration::from_secs_f64(self.frames.len() as f64 / f64::from(self.rate))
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

fn open(sound: Sound, device: &str) -> Result<(Stream, Duration), cpal::Error> {
    let host = cpal::default_host();
    let chosen = device.parse().ok().and_then(|id| host.device_by_id(&id));
    let device = chosen.or_else(|| host.default_output_device()).ok_or(cpal::ErrorKind::DeviceNotAvailable)?;
    let config = device.default_output_config()?;
    let clip = Arc::new(Clip::decode(sound.file()).at_rate(config.sample_rate()));
    let length = clip.length();
    let stream = match config.sample_format() {
        SampleFormat::I16 => play::<i16>(&device, config.into(), clip, || {}),
        SampleFormat::I32 => play::<i32>(&device, config.into(), clip, || {}),
        SampleFormat::U16 => play::<u16>(&device, config.into(), clip, || {}),
        SampleFormat::F32 => play::<f32>(&device, config.into(), clip, || {}),
        _ => Err(cpal::ErrorKind::UnsupportedConfig.into()),
    }?;
    stream.play()?;
    Ok((stream, length))
}

/// `on_end` runs once, when the device has taken the last sample.
fn play<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, clip: Arc<Clip>, mut on_end: impl FnMut() + Send + 'static) -> Result<Stream, cpal::Error> {
    let channels = usize::from(config.channels);
    let mut place = 0;
    device.build_output_stream(
        config,
        move |out: &mut [T], _| {
            for samples in out.chunks_mut(channels) {
                let frame = clip.frames.get(place).copied().unwrap_or_default();
                place += 1;
                if place == clip.frames.len() {
                    on_end();
                }
                write(samples, frame);
            }
        },
        |error| eprintln!("the sound broke off: {error}"),
        None,
    )
}

/// One moment for all speakers; a single one gets both sides.
fn write<T: SizedSample + FromSample<f32>>(samples: &mut [T], frame: [f32; 2]) {
    let [left, right] = frame.map(|sample| sample * VOLUME);
    match samples {
        [one] => *one = T::from_sample(f32::midpoint(left, right)),
        _ => {
            for (index, sample) in samples.iter_mut().enumerate() {
                *sample = T::from_sample([left, right].get(index).copied().unwrap_or(0.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_can_be_decoded() {
        for sound in Sound::ALL {
            let clip = Clip::decode(sound.file());
            assert_eq!(clip.rate, 48000, "{sound:?}");
            assert!(clip.frames.iter().any(|frame| frame[0].abs() > 0.01), "{sound:?} is silent");
            let length = clip.length();
            let other = clip.at_rate(44100).length();
            assert!(length.abs_diff(other) < Duration::from_millis(1), "{sound:?}: {length:?} {other:?}");
        }
    }

    #[test]
    fn one_speaker_gets_both_sides() {
        let (mut one, mut four) = ([0.0_f32], [9.0_f32; 4]);
        write(&mut one, [1.0, 0.0]);
        write(&mut four, [1.0, 0.5]);
        assert_eq!((one, four), ([0.25], [0.5, 0.25, 0.0, 0.0]));
    }
    /// Makes no noise, but needs a speaker: `cargo test speaker -- --ignored`.
    #[test]
    #[ignore = "needs a sound card"]
    fn a_speaker_takes_all_samples() {
        let device = cpal::default_host().default_output_device().expect("a speaker");
        let config = device.default_output_config().unwrap();
        assert_eq!(config.sample_format(), SampleFormat::F32);
        let clip = Arc::new(Clip { rate: config.sample_rate(), frames: vec![[0.0; 2]; config.sample_rate() as usize / 4] });
        let started = std::time::Instant::now();
        let (sender, receiver) = channel();
        let stream = play::<f32>(&device, config.into(), clip, move || sender.send(started.elapsed()).unwrap()).unwrap();
        stream.play().unwrap();
        let took = receiver.recv_timeout(Duration::from_secs(5)).expect("the sound ends");
        assert!(took < Duration::from_secs(2), "{took:?}");
        println!("a quarter of a second took {took:?} with opening the device");
    }
}
