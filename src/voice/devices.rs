//! The microphones and speakers of this computer, all at 48,000 moments per second with a left and a right side.

use std::{
    sync::{Arc, Mutex, Weak},
    thread,
    time::{Duration, Instant},
};

use cpal::{
    FromSample, SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use super::Hardware;

pub const RATE: u32 = 48_000;
/// The moments of 10 ms, the piece in which sound is processed and sent.
pub const BLOCK: usize = RATE as usize / 100;

/// What each side of a sound is at one moment, from -1 to 1.
pub type Frame = [f32; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// What the settings remember; it stays the same when the device is plugged in again.
    pub id: String,
    pub name: String,
}

/// A device at work; it stops when this is dropped.
pub enum Line {
    Device { _stream: Stream },
    Pretend { _token: Arc<()> },
}

/// Stands for a microphone and a speaker where the real ones must rest.
#[derive(Default)]
pub struct Pretend {
    /// What the microphone hears, once.
    pub says: Mutex<Vec<Frame>>,
    /// What other programs play, once.
    pub plays: Mutex<Vec<Frame>>,
    /// What the speaker played, if someone wants to know it.
    pub heard: Option<Mutex<Vec<Frame>>>,
}

/// Something to say: four notes per second, other ones on each side.
pub fn melody(seconds: f32) -> Vec<Frame> {
    const NOTES: [f32; 8] = [262.0, 330.0, 392.0, 523.0, 440.0, 349.0, 294.0, 587.0];
    let length = RATE as usize / 4;
    let at = |index: usize, side: usize| {
        let (note, place) = (index / length, index % length);
        // Every note begins and ends softly.
        let edge = (place.min(length - 1 - place) as f32 / 480.0).min(1.0);
        let pitch = NOTES[(note + side * 3) % NOTES.len()];
        (std::f32::consts::TAU * pitch * index as f32 / RATE as f32).sin() * edge * 0.3
    };
    (0..(seconds * RATE as f32) as usize).map(|index| [at(index, 0), at(index, 1)]).collect()
}

/// Runs `act` every 10 ms as long as the line is there.
fn pretend(mut act: impl FnMut() + Send + 'static) -> Line {
    let token = Arc::new(());
    let line: Weak<()> = Arc::downgrade(&token);
    thread::spawn(move || {
        let mut next = Instant::now();
        while line.strong_count() > 0 {
            act();
            next += Duration::from_millis(10);
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    });
    Line::Pretend { _token: token }
}

/// Takes the next 10 ms, silent when there is nothing left.
fn next_of(sound: &Mutex<Vec<Frame>>) -> [Frame; BLOCK] {
    let mut block = [[0.0; 2]; BLOCK];
    let mut sound = sound.lock().unwrap();
    let count = sound.len().min(BLOCK);
    block[..count].copy_from_slice(&sound[..count]);
    sound.drain(..count);
    block
}

/// The usual one comes first.
pub fn microphones() -> Vec<Device> {
    let host = cpal::default_host();
    list(host.default_input_device(), host.input_devices().into_iter().flatten())
}

pub fn speakers() -> Vec<Device> {
    let host = cpal::default_host();
    list(host.default_output_device(), host.output_devices().into_iter().flatten())
}

fn list(usual: Option<cpal::Device>, all: impl Iterator<Item = cpal::Device>) -> Vec<Device> {
    let mut found: Vec<Device> = Vec::new();
    for device in usual.into_iter().chain(all) {
        let (Ok(id), Ok(description)) = (device.id(), device.description()) else { continue };
        let device = Device { id: id.to_string(), name: description.name().to_owned() };
        if !found.contains(&device) {
            found.push(device);
        }
    }
    found
}

/// Hands what the microphone hears to `take` until the line is dropped. An unknown `id` means the usual microphone.
pub fn listen(hardware: &Hardware, id: &str, mut take: impl FnMut(&[Frame]) + Send + 'static) -> Result<Line, String> {
    if let Hardware::Pretend(pretended) = hardware {
        let pretended = pretended.clone();
        return Ok(pretend(move || take(&next_of(&pretended.says))));
    }
    let open = || {
        let host = cpal::default_host();
        let device = chosen(&host, id).or_else(|| host.default_input_device()).ok_or(cpal::ErrorKind::DeviceNotAvailable)?;
        let config = device.default_input_config()?;
        start_recording(&device, config, take)
    };
    open().map(|stream| Line::Device { _stream: stream }).map_err(|error: cpal::Error| error.to_string())
}

/// Hands what all programs play on the usual speaker to `take` until the line is dropped. That includes this program.
///
/// Windows allows it without asking. macOS (14.6 and later) asks the user once, and gives silence until they agree.
pub fn overhear(hardware: &Hardware, mut take: impl FnMut(&[Frame]) + Send + 'static) -> Result<Line, String> {
    if let Hardware::Pretend(pretended) = hardware {
        let pretended = pretended.clone();
        return Ok(pretend(move || take(&next_of(&pretended.plays))));
    }
    let open = || {
        let device = cpal::default_host().default_output_device().ok_or(cpal::ErrorKind::DeviceNotAvailable)?;
        // cpal would open the microphone of a headset instead of what it plays.
        if cfg!(target_os = "macos") && device.supports_input() {
            return Err(cpal::ErrorKind::UnsupportedConfig.into());
        }
        let config = device.default_output_config()?;
        start_recording(&device, config, take)
    };
    open().map(|stream| Line::Device { _stream: stream }).map_err(|error: cpal::Error| error.to_string())
}

/// Plays what `give` fills in until the line is dropped. An unknown `id` means the usual speaker.
pub fn play(hardware: &Hardware, id: &str, mut give: impl FnMut(&mut [Frame]) + Send + 'static) -> Result<Line, String> {
    if let Hardware::Pretend(pretended) = hardware {
        let pretended = pretended.clone();
        return Ok(pretend(move || {
            let mut block = [[0.0; 2]; BLOCK];
            give(&mut block);
            if let Some(heard) = &pretended.heard {
                heard.lock().unwrap().extend_from_slice(&block);
            }
        }));
    }
    let open = || {
        let host = cpal::default_host();
        let device = chosen(&host, id).or_else(|| host.default_output_device()).ok_or(cpal::ErrorKind::DeviceNotAvailable)?;
        let config = device.default_output_config()?;
        let stream = match config.sample_format() {
            SampleFormat::I16 => speak::<i16>(&device, config.into(), give),
            SampleFormat::I32 => speak::<i32>(&device, config.into(), give),
            SampleFormat::U16 => speak::<u16>(&device, config.into(), give),
            SampleFormat::F32 => speak::<f32>(&device, config.into(), give),
            _ => Err(cpal::ErrorKind::UnsupportedConfig.into()),
        }?;
        stream.play()?;
        Ok(stream)
    };
    open().map(|stream| Line::Device { _stream: stream }).map_err(|error: cpal::Error| error.to_string())
}

fn chosen(host: &cpal::Host, id: &str) -> Option<cpal::Device> {
    id.parse().ok().and_then(|id| host.device_by_id(&id))
}

fn start_recording(device: &cpal::Device, config: SupportedStreamConfig, take: impl FnMut(&[Frame]) + Send + 'static) -> Result<Stream, cpal::Error> {
    let stream = match config.sample_format() {
        SampleFormat::I16 => record::<i16>(device, config.into(), take),
        SampleFormat::I32 => record::<i32>(device, config.into(), take),
        SampleFormat::U16 => record::<u16>(device, config.into(), take),
        SampleFormat::F32 => record::<f32>(device, config.into(), take),
        _ => Err(cpal::ErrorKind::UnsupportedConfig.into()),
    }?;
    stream.play()?;
    Ok(stream)
}

fn record<T: SizedSample>(device: &cpal::Device, config: StreamConfig, mut take: impl FnMut(&[Frame]) + Send + 'static) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let mut converter = Converter::new(config.sample_rate, RATE);
    let mut frames = Vec::new();
    device.build_input_stream(
        config,
        move |samples: &[T], _| {
            frames.clear();
            for moment in samples.chunks_exact(channels) {
                converter.add(both_sides(moment), &mut frames);
            }
            take(&frames);
        },
        |error| eprintln!("the sound that comes in broke off: {error}"),
        None,
    )
}

fn speak<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, mut give: impl FnMut(&mut [Frame]) + Send + 'static) -> Result<Stream, cpal::Error> {
    let channels = usize::from(config.channels);
    let mut converter = Converter::new(RATE, config.sample_rate);
    let (mut block, mut ready, mut place) = ([[0.0; 2]; BLOCK], Vec::new(), 0);
    device.build_output_stream(
        config,
        move |samples: &mut [T], _| {
            for moment in samples.chunks_mut(channels) {
                while place == ready.len() {
                    ready.clear();
                    place = 0;
                    block.fill([0.0; 2]);
                    give(&mut block);
                    for frame in block {
                        converter.add(frame, &mut ready);
                    }
                }
                write(moment, ready[place]);
                place += 1;
            }
        },
        |error| eprintln!("the speaker broke off: {error}"),
        None,
    )
}

/// A microphone with one side is heard on both.
fn both_sides<T: Copy>(moment: &[T]) -> Frame
where
    f32: FromSample<T>,
{
    let left = f32::from_sample_(moment[0]);
    [left, moment.get(1).map_or(left, |right| f32::from_sample_(*right))]
}

/// One moment for all speakers; a single one gets both sides.
fn write<T: SizedSample + FromSample<f32>>(samples: &mut [T], [left, right]: Frame) {
    match samples {
        [one] => *one = T::from_sample(f32::midpoint(left, right)),
        _ => {
            for (index, sample) in samples.iter_mut().enumerate() {
                *sample = T::from_sample([left, right].get(index).copied().unwrap_or(0.0));
            }
        }
    }
}

/// Changes how many moments a second has, for sounds that arrive piece by piece.
struct Converter {
    /// How far the next moment is from the last one, measured in moments that come in.
    step: f64,
    place: f64,
    last: Frame,
}

impl Converter {
    fn new(from: u32, to: u32) -> Self {
        Self { step: f64::from(from) / f64::from(to), place: 0.0, last: [0.0; 2] }
    }

    fn add(&mut self, frame: Frame, out: &mut Vec<Frame>) {
        while self.place < 1.0 {
            let part = self.place as f32;
            // Without a change of the rate, the moments pass one step later and untouched.
            out.push([0, 1].map(|side| self.last[side] + (frame[side] - self.last[side]) * part));
            self.place += self.step;
        }
        self.place -= 1.0;
        self.last = frame;
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    fn converted(from: u32, to: u32) -> Vec<Frame> {
        let mut converter = Converter::new(from, to);
        let mut out = Vec::new();
        for index in 0..from {
            let value = (TAU * 440.0 * index as f32 / from as f32).sin();
            converter.add([value, -value], &mut out);
        }
        out
    }

    #[test]
    fn a_second_stays_a_second() {
        for (from, to) in [(48_000, 48_000), (44_100, 48_000), (48_000, 44_100), (16_000, 48_000), (96_000, 48_000)] {
            let frames = converted(from, to);
            assert!((frames.len() as i64 - i64::from(to)).abs() <= 1, "{from} to {to}: {}", frames.len());
            // The tone keeps its height: 440 times per second from below to above.
            let rises = frames.windows(2).filter(|pair| pair[0][0] <= 0.0 && pair[1][0] > 0.0).count();
            assert!((439..=441).contains(&rises), "{from} to {to}: {rises}");
            assert!(frames.iter().all(|[left, right]| (left + right).abs() < 1e-6));
        }
    }

    #[test]
    fn one_microphone_is_heard_on_both_sides() {
        assert_eq!(both_sides(&[0.5_f32]), [0.5, 0.5]);
        assert_eq!(both_sides(&[0.5_f32, 0.25, 0.75]), [0.5, 0.25]);
        assert_eq!(both_sides(&[i16::MIN, 0]), [-1.0, 0.0]);
    }

    #[test]
    fn one_speaker_gets_both_sides() {
        let (mut one, mut four) = ([0.0_f32], [9.0_f32; 4]);
        write(&mut one, [1.0, 0.0]);
        write(&mut four, [1.0, 0.5]);
        assert_eq!((one, four), ([0.5], [1.0, 0.5, 0.0, 0.0]));
    }

    /// Reads names only: `cargo test this_computer -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a sound card"]
    fn the_devices_of_this_computer() {
        for (kind, devices) in [("microphones", microphones()), ("speakers", speakers())] {
            println!("{kind}: {}", devices.len());
            assert!(devices.iter().all(|device| !device.name.is_empty() && !device.id.is_empty()));
        }
    }

    /// Listens for three seconds and tells only how loud it was: `cargo test this_microphone -- --ignored --nocapture`.
    #[test]
    #[ignore = "listens to the room"]
    fn what_this_microphone_hears() {
        use std::sync::mpsc;
        let (tell, told) = mpsc::channel();
        let line = listen(&Hardware::Computer, "", move |frames| {
            let top = frames.iter().flatten().fold(0.0_f32, |top, side| top.max(side.abs()));
            let _ = tell.send((frames.len(), top));
        })
        .unwrap();
        thread::sleep(Duration::from_secs(3));
        drop(line);
        let pieces: Vec<(usize, f32)> = told.iter().collect();
        let (count, top) = pieces.iter().fold((0, 0.0_f32), |(count, top), piece| (count + piece.0, top.max(piece.1)));
        println!("{} pieces, {count} frames at 48 kHz, the loudest {top:.5}", pieces.len());
        assert!((100_000..150_000).contains(&count), "{count}");
        assert!(top > 0.0, "only silence: is the microphone allowed?");
    }
}
