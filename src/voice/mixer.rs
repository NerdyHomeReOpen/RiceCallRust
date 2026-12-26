//! Puts the sounds of the others together for the speaker and notices who talks.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, atomic::Ordering::Relaxed, mpsc::Sender},
};

use super::{Frame, Shared, Source, level::Meter, microphone::Piece};

/// When more than this waits for the speaker (60 ms), the user hears the others too late…
const MOST: usize = 48 * 60;
/// …and all but this (20 ms) is left out.
const ENOUGH: usize = 48 * 20;

pub struct Mixer {
    shared: Arc<Shared>,
    pub talkers: Mutex<Vec<Talker>>,
    /// Wants to know what the speaker plays, to take it out of what the microphone hears.
    echo: Mutex<Option<Sender<Piece>>>,
}

/// Somebody who has the microphone.
pub struct Talker {
    pub user: String,
    pub producer: String,
    /// The place of the sound in the connection.
    pub place: String,
    /// Adds what has arrived since the last time.
    source: Box<dyn FnMut(&mut VecDeque<Frame>) + Send>,
    waiting: VecDeque<Frame>,
    meter: Meter,
}

/// Leaves out the oldest sound when too much waits.
pub fn catch_up(waiting: &mut VecDeque<Frame>) {
    if waiting.len() > MOST {
        waiting.drain(..waiting.len() - ENOUGH);
    }
}

impl Talker {
    pub fn new(user: &str, producer: &str, place: String, source: Box<dyn FnMut(&mut VecDeque<Frame>) + Send>) -> Self {
        Self { user: user.to_owned(), producer: producer.to_owned(), place, source, waiting: VecDeque::new(), meter: Meter::default() }
    }
}

impl Mixer {
    pub fn new(shared: Arc<Shared>) -> Self {
        Self { shared, talkers: Default::default(), echo: Default::default() }
    }

    pub fn set_echo(&self, echo: Option<Sender<Piece>>) {
        *self.echo.lock().unwrap() = echo;
    }

    /// Fills in the next sound for the speaker; `out` is silent before.
    pub fn give(&self, out: &mut [Frame]) {
        let mut has_changed = false;
        for talker in self.talkers.lock().unwrap().iter_mut() {
            (talker.source)(&mut talker.waiting);
            catch_up(&mut talker.waiting);
            let is_muted = self.shared.muted.lock().unwrap().contains(&talker.user);
            for frame in out.iter_mut() {
                // Too late for the speaker: a gap.
                let heard = talker.waiting.pop_front().filter(|_| !is_muted).unwrap_or_default();
                talker.meter.add(&[heard]);
                *frame = [frame[0] + heard[0], frame[1] + heard[1]];
            }
            let mut talking = self.shared.talking.lock().unwrap();
            has_changed |= if talker.meter.loudness() > 0.0 { talking.insert(talker.user.clone()) } else { talking.remove(&talker.user) };
        }
        let volume = f32::from_bits(self.shared.speaker_volume.load(Relaxed));
        for frame in out.iter_mut() {
            *frame = frame.map(|side| (side * volume).clamp(-1.0, 1.0));
        }
        self.shared.record(Source::Speaker, out);
        if let Some(echo) = &*self.echo.lock().unwrap() {
            let _ = echo.send(Piece::Played(out.to_vec()));
        }
        if has_changed {
            self.shared.ctx.request_repaint();
        }
    }

    /// Takes out whom `is_gone` names.
    pub fn remove(&self, is_gone: impl Fn(&Talker) -> bool) -> Vec<Talker> {
        let gone: Vec<Talker> = self.talkers.lock().unwrap().extract_if(.., |talker| is_gone(talker)).collect();
        let mut talking = self.shared.talking.lock().unwrap();
        for talker in &gone {
            talking.remove(&talker.user);
        }
        if !gone.is_empty() {
            self.shared.ctx.request_repaint();
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::Context;

    use super::*;

    fn mixer(sounds: &[(&str, f32)]) -> Mixer {
        let mixer = Mixer::new(Arc::new(Shared::new(&Context::default())));
        for (user, value) in sounds.iter().copied() {
            let source = move |waiting: &mut VecDeque<Frame>| waiting.extend([[value, -value]; 480]);
            mixer.talkers.lock().unwrap().push(Talker::new(user, user, "0".into(), Box::new(source)));
        }
        mixer
    }

    fn talking(mixer: &Mixer) -> Vec<String> {
        let mut names: Vec<String> = mixer.shared.talking.lock().unwrap().iter().cloned().collect();
        names.sort();
        names
    }

    #[test]
    fn everybody_is_heard_at_once() {
        let mixer = mixer(&[("a", 0.25), ("b", 0.5), ("silent", 0.0)]);
        let mut out = [[0.0; 2]; 480];
        mixer.give(&mut out);
        assert_eq!(out[479], [0.75, -0.75]);
        // Both sides together are silent here, which the measurement of the App does not notice either.
        assert_eq!(talking(&mixer), Vec::<String>::new());
    }

    #[test]
    fn who_is_muted_is_not_heard() {
        let mixer = mixer(&[]);
        for user in ["a", "b"] {
            let source = |waiting: &mut VecDeque<Frame>| waiting.extend([[0.5; 2]; 480]);
            mixer.talkers.lock().unwrap().push(Talker::new(user, user, "0".into(), Box::new(source)));
        }
        mixer.shared.muted.lock().unwrap().insert("a".into());
        mixer.shared.speaker_volume.store(0.5_f32.to_bits(), Relaxed);
        let mut out = [[0.0; 2]; 480];
        mixer.give(&mut out);
        assert_eq!(out[0], [0.25; 2]);
        assert_eq!(talking(&mixer), ["b"]);
        assert_eq!(mixer.remove(|talker| talker.user == "b").len(), 1);
        assert_eq!(talking(&mixer), Vec::<String>::new());
    }

    #[test]
    fn late_sound_is_left_out() {
        let mixer = mixer(&[]);
        let mut is_first = true;
        let source = move |waiting: &mut VecDeque<Frame>| {
            let count = if std::mem::take(&mut is_first) { 48 * 100 } else { 480 };
            waiting.extend(vec![[0.1; 2]; count]);
        };
        mixer.talkers.lock().unwrap().push(Talker::new("a", "a", "0".into(), Box::new(source)));
        mixer.give(&mut [[0.0; 2]; 480]);
        assert_eq!(mixer.talkers.lock().unwrap()[0].waiting.len(), ENOUGH - 480);
    }
}
