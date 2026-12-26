//! What the user says, on its way from the microphone to the channel.

use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::Ordering::Relaxed,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

use super::{
    Frame, Hardware, Outlet, Shared, Source, Wanted,
    clean::Cleaner,
    devices::{self, BLOCK, Line},
    level::Meter,
    mixer::catch_up,
};

/// Every how many blocks of 10 ms the loudness is shown.
const SHOW_EVERY: u32 = 5;

pub enum Piece {
    Heard(Vec<Frame>),
    /// What the speaker played at the same time.
    Played(Vec<Frame>),
    /// What the computer plays, to be sent as well.
    Mixed(Vec<Frame>),
    End,
}

/// Listens until it is dropped.
pub struct Microphone {
    _line: Line,
    pieces: Sender<Piece>,
}

impl Microphone {
    pub fn open(hardware: &Hardware, wanted: &Wanted, shared: Arc<Shared>, outlet: Outlet) -> Result<Self, String> {
        let (pieces, inbox) = channel();
        let line = devices::listen(hardware, &wanted.microphone, {
            let pieces = pieces.clone();
            move |frames| drop(pieces.send(Piece::Heard(frames.to_vec())))
        })?;
        let (has_echo_cancellation, has_noise_cancellation) = (wanted.has_echo_cancellation, wanted.has_noise_cancellation);
        let work = move || {
            let cleaner = Cleaner::new(has_echo_cancellation, has_noise_cancellation);
            Worker { shared, outlet, cleaner, mixed: VecDeque::new(), meter: Meter::default(), count: 0 }.run(&inbox);
        };
        thread::Builder::new().name("microphone".into()).spawn(work).map_err(|error| error.to_string())?;
        Ok(Self { _line: line, pieces })
    }

    /// Takes what the speaker plays, and what the computer plays.
    pub fn inlet(&self) -> Sender<Piece> {
        self.pieces.clone()
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        let _ = self.pieces.send(Piece::End);
    }
}

struct Worker {
    shared: Arc<Shared>,
    outlet: Outlet,
    cleaner: Cleaner,
    /// The sound of the computer that is not sent yet.
    mixed: VecDeque<Frame>,
    meter: Meter,
    count: u32,
}

impl Worker {
    fn run(mut self, pieces: &Receiver<Piece>) {
        let (mut heard, mut played) = (Vec::new(), Vec::new());
        loop {
            match pieces.recv() {
                Ok(Piece::Heard(frames)) => in_blocks(&mut heard, &frames, |block| self.process(block)),
                Ok(Piece::Played(frames)) => in_blocks(&mut played, &frames, |block| self.cleaner.played(block)),
                Ok(Piece::Mixed(frames)) => {
                    self.mixed.extend(frames);
                    catch_up(&mut self.mixed);
                }
                Ok(Piece::End) | Err(_) => break,
            }
        }
        self.show(0, false);
    }

    fn process(&mut self, block: &mut [Frame; BLOCK]) {
        self.cleaner.clean(block);
        let volume = if self.shared.is_open.load(Relaxed) { f32::from_bits(self.shared.microphone_volume.load(Relaxed)) } else { 0.0 };
        for frame in block.iter_mut() {
            let mixed = self.mixed.pop_front().unwrap_or_default();
            *frame = [0, 1].map(|side| (frame[side] * volume + mixed[side]).clamp(-1.0, 1.0));
        }
        self.meter.add(block);
        let percent = self.meter.percent();
        let is_talking = percent > self.shared.threshold.load(Relaxed);
        if !is_talking {
            // The others get silence instead of noise.
            block.fill([0.0; 2]);
        }
        self.shared.record(Source::Microphone, block);
        if let Some(outlet) = &mut *self.outlet.lock().unwrap() {
            outlet(block);
        }
        self.count += 1;
        if self.count.is_multiple_of(SHOW_EVERY) || is_talking != self.shared.is_talking.load(Relaxed) {
            self.show(if is_talking { percent } else { 0 }, is_talking);
        }
    }

    fn show(&self, percent: i32, is_talking: bool) {
        let old = (self.shared.percent.swap(percent, Relaxed), self.shared.is_talking.swap(is_talking, Relaxed));
        if old != (percent, is_talking) {
            self.shared.ctx.request_repaint();
        }
    }
}

/// Cuts what comes in any size into blocks of 10 ms.
fn in_blocks(waiting: &mut Vec<Frame>, frames: &[Frame], mut act: impl FnMut(&mut [Frame; BLOCK])) {
    waiting.extend_from_slice(frames);
    let (blocks, _) = waiting.as_chunks_mut::<BLOCK>();
    let used = blocks.len() * BLOCK;
    blocks.iter_mut().for_each(&mut act);
    waiting.drain(..used);
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use eframe::egui::Context;

    use super::*;

    /// What reaches the channel when the microphone hears a second of a tone.
    fn sent(loudness: f32, prepare: impl Fn(&Shared)) -> (Vec<Frame>, i32) {
        let shared = Arc::new(Shared::new(&Context::default()));
        prepare(&shared);
        let taken = Arc::new(Mutex::new(Vec::new()));
        let outlet: Outlet = Arc::new(Mutex::new(Some(Box::new({
            let taken = taken.clone();
            move |block: &[Frame; BLOCK]| taken.lock().unwrap().extend_from_slice(block)
        }))));
        let mut worker = Worker { shared: shared.clone(), outlet, cleaner: Cleaner::new(false, false), mixed: VecDeque::new(), meter: Meter::default(), count: 0 };
        let tone: Vec<Frame> = (0..48_000).map(|index| [(index as f32 * 0.05).sin() * loudness; 2]).collect();
        let mut waiting = Vec::new();
        for piece in tone.chunks(700) {
            in_blocks(&mut waiting, piece, |block| worker.process(block));
        }
        let frames = std::mem::take(&mut *taken.lock().unwrap());
        (frames, shared.percent.load(Relaxed))
    }

    fn top(frames: &[Frame]) -> f32 {
        frames.iter().map(|frame| frame[0].abs()).fold(0.0, f32::max)
    }

    #[test]
    fn a_voice_passes_and_noise_does_not() {
        let (frames, percent) = sent(0.5, |_| {});
        assert_eq!(frames.len(), 48_000);
        assert!((0.49..=0.5).contains(&top(&frames)) && percent > 60, "{} {percent}", top(&frames));
        let (frames, percent) = sent(0.005, |_| {});
        assert_eq!((top(&frames), percent), (0.0, 0));
        let (frames, percent) = sent(0.5, |shared| shared.threshold.store(90, Relaxed));
        assert_eq!((top(&frames), percent), (0.0, 0));
    }

    #[test]
    fn without_the_key_nothing_is_sent() {
        let (frames, percent) = sent(0.5, |shared| shared.is_open.store(false, Relaxed));
        assert_eq!((top(&frames), percent), (0.0, 0));
    }

    #[test]
    fn the_volume_changes_the_voice() {
        let (frames, _) = sent(0.1, |shared| shared.microphone_volume.store(5.0_f32.to_bits(), Relaxed));
        assert!((0.49..=0.51).contains(&top(&frames)), "{}", top(&frames));
        let (frames, _) = sent(0.9, |shared| shared.microphone_volume.store(5.0_f32.to_bits(), Relaxed));
        assert_eq!(top(&frames), 1.0);
    }
    /// What reaches the channel in each block while the computer plays a steady sound of 0.25 and the microphone hears another one.
    fn sent_with_mixed(voice: f32, is_open: bool, mixed_blocks: usize) -> Vec<f32> {
        let shared = Arc::new(Shared::new(&Context::default()));
        shared.is_open.store(is_open, Relaxed);
        let taken = Arc::new(Mutex::new(Vec::new()));
        let outlet: Outlet = Arc::new(Mutex::new(Some(Box::new({
            let taken = taken.clone();
            move |block: &[Frame; BLOCK]| taken.lock().unwrap().push(block[BLOCK / 2][1])
        }))));
        let (pieces, inbox) = channel();
        for _ in 0..mixed_blocks {
            pieces.send(Piece::Mixed(vec![[0.0, 0.25]; BLOCK])).unwrap();
        }
        for _ in 0..20 {
            pieces.send(Piece::Heard(vec![[voice; 2]; BLOCK])).unwrap();
        }
        pieces.send(Piece::End).unwrap();
        Worker { shared, outlet, cleaner: Cleaner::new(false, false), mixed: VecDeque::new(), meter: Meter::default(), count: 0 }.run(&inbox);
        std::mem::take(&mut *taken.lock().unwrap())
    }

    #[test]
    fn the_sound_of_the_computer_is_added_to_the_voice() {
        assert_eq!(sent_with_mixed(0.5, true, 2)[..3], [0.75, 0.75, 0.5]);
        assert_eq!(sent_with_mixed(0.9, true, 2)[..3], [1.0, 1.0, 0.9]);
    }

    #[test]
    fn the_sound_of_the_computer_needs_no_key() {
        assert_eq!(sent_with_mixed(0.5, false, 2)[..3], [0.25, 0.25, 0.0]);
    }

    #[test]
    fn sound_of_the_computer_that_comes_too_fast_is_left_out() {
        let sent = sent_with_mixed(0.0, true, 100);
        assert!(sent.iter().filter(|value| **value > 0.0).count() <= 6, "{sent:?}");
    }
}
