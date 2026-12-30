//! The sound of the voice groups: the microphone, the speaker and the connections of both.
//!
//! The App says how things should be, and a thread of its own makes them so, because devices and the service take time.
//! With the feature `voice`, sound goes through Main Service; without it only the microphone can be tried out.

mod clean;
pub mod devices;
mod level;
mod microphone;
#[cfg_attr(not(feature = "voice"), allow(dead_code))]
mod mixer;
pub mod recorder;
#[cfg(feature = "voice")]
mod room;
#[cfg(feature = "voice")]
mod sdp;
#[cfg(feature = "voice")]
mod sfu;

use std::{
    collections::HashSet,
    fs::File,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Duration,
};

use eframe::egui::Context;

pub use self::devices::{Frame, Pretend};
use self::{
    devices::{BLOCK, Line},
    microphone::{Microphone, Piece},
    mixer::Mixer,
    recorder::{Source, Tape},
};
use crate::net::Asker;

/// How often the connections are looked at.
const CHECK_EVERY: Duration = Duration::from_millis(500);

/// Where sound comes from and goes to.
#[derive(Clone)]
pub enum Hardware {
    /// The microphone and the speaker that the user chose.
    Computer,
    /// Neither is touched, for pictures and tests: they must not listen to a room or make a noise in it.
    Pretend(Arc<Pretend>),
}

/// How things should be. The App says it again and again; only changes do something.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Wanted {
    /// The user has the microphone.
    pub is_taken: bool,
    /// Ids of devices; empty for the usual ones.
    pub microphone: String,
    pub speaker: String,
    pub has_echo_cancellation: bool,
    pub has_noise_cancellation: bool,
    /// What the computer plays is sent, too.
    pub is_mixing: bool,
    pub bitrate: u32,
}

/// What the sound's threads look at for every piece of sound, and what they show.
pub struct Shared {
    microphone_volume: AtomicU32,
    speaker_volume: AtomicU32,
    threshold: AtomicI32,
    /// No key has to be pressed to speak, or it is.
    is_open: AtomicBool,
    /// The users whom this one does not want to hear.
    muted: Mutex<HashSet<String>>,

    /// The loudness of the microphone while it is above the threshold, otherwise 0.
    percent: AtomicI32,
    is_talking: AtomicBool,
    talking: Mutex<HashSet<String>>,
    /// Milliseconds to the service and back.
    round_trip: AtomicU32,
    /// How often the service has let the user into a channel. What is being asked for the time before is no longer wanted.
    entries: AtomicU32,
    /// How often the connection that sends the user's voice broke.
    breaks: AtomicU32,
    /// What is said and heard is recorded there.
    tape: Mutex<Option<Tape>>,
    ctx: Context,
}

impl Shared {
    fn record(&self, source: Source, frames: &[Frame]) {
        if let Some(tape) = &*self.tape.lock().unwrap() {
            tape.add(source, frames);
        }
    }

    fn new(ctx: &Context) -> Self {
        Self {
            microphone_volume: AtomicU32::new(1.0_f32.to_bits()),
            speaker_volume: AtomicU32::new(1.0_f32.to_bits()),
            threshold: AtomicI32::new(1),
            is_open: AtomicBool::new(true),
            muted: Default::default(),
            percent: AtomicI32::new(0),
            is_talking: AtomicBool::new(false),
            talking: Default::default(),
            round_trip: AtomicU32::new(0),
            entries: AtomicU32::new(0),
            breaks: AtomicU32::new(0),
            tape: Default::default(),
            ctx: ctx.clone(),
        }
    }
}

/// Settings that work at once, without a new device or connection.
pub struct Dials {
    /// 1 leaves the sound as it is.
    pub microphone_volume: f32,
    pub speaker_volume: f32,
    /// From 0 to 100.
    pub threshold: i32,
    pub is_open: bool,
    /// Ids of the users whom this one does not want to hear.
    pub muted: HashSet<String>,
}

/// Somebody who speaks: the ids of the user and of the sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    pub user: String,
    pub producer: String,
}

enum Command {
    Want(Wanted),
    Enter { asker: Asker, channel: String, me: String, speakers: Option<Vec<Speaker>> },
    Leave,
    Add(Speaker),
    Remove { producer: String },
}

/// The App's side. The default one does nothing.
#[derive(Default)]
pub struct Voice {
    link: Option<(Sender<Command>, Arc<Shared>)>,
    wanted: Wanted,
}

impl Voice {
    pub fn start(ctx: &Context, hardware: Hardware) -> Self {
        let (commands, inbox) = channel();
        let shared = Arc::new(Shared::new(ctx));
        let engine = Engine::new(shared.clone(), hardware);
        let thread = thread::Builder::new().name("voice".into()).spawn(move || run(&inbox, engine));
        Self { link: thread.is_ok().then_some((commands, shared)), wanted: Wanted::default() }
    }

    /// Without a thread, and something that says whether the connections were ended since the last time.
    #[cfg(test)]
    pub fn watched() -> (Self, impl Fn() -> bool) {
        let (commands, inbox) = channel();
        let voice = Self { link: Some((commands, Arc::new(Shared::new(&Context::default())))), wanted: Wanted::default() };
        (voice, move || inbox.try_iter().any(|command| matches!(command, Command::Leave)))
    }

    pub fn want(&mut self, wanted: Wanted) {
        if self.wanted != wanted {
            self.wanted = wanted.clone();
            self.send(Command::Want(wanted));
        }
    }

    pub fn turn(&self, dials: Dials) {
        let Some((_, shared)) = &self.link else { return };
        shared.microphone_volume.store(dials.microphone_volume.to_bits(), Relaxed);
        shared.speaker_volume.store(dials.speaker_volume.to_bits(), Relaxed);
        shared.threshold.store(dials.threshold, Relaxed);
        shared.is_open.store(dials.is_open, Relaxed);
        *shared.muted.lock().unwrap() = dials.muted;
    }

    /// The service let the user into a channel, or tells it again after a lost connection.
    /// Newer services also say who speaks there.
    pub fn enter(&self, asker: Asker, channel: &str, me: String, speakers: Option<Vec<Speaker>>) {
        if let Some((_, shared)) = &self.link {
            shared.entries.fetch_add(1, Relaxed);
        }
        self.send(Command::Enter { asker, channel: channel.to_owned(), me, speakers });
    }

    pub fn leave(&self) {
        self.send(Command::Leave);
    }

    /// Somebody else in the channel has taken the microphone.
    pub fn add(&self, speaker: Speaker) {
        self.send(Command::Add(speaker));
    }

    pub fn remove(&self, producer: &str) {
        self.send(Command::Remove { producer: producer.to_owned() });
    }

    /// Records what the user says and hears into this file, from now on until the next call.
    pub fn record(&self, file: Option<File>) -> std::io::Result<()> {
        let tape = file.map(Tape::start).transpose()?;
        if let Some((_, shared)) = &self.link {
            *shared.tape.lock().unwrap() = tape;
        }
        Ok(())
    }

    /// Without the threads for sound there is nothing to record.
    pub fn has_sound(&self) -> bool {
        self.link.is_some()
    }

    /// How loud the user speaks, from 0 to 100. 0 means that nothing is sent.
    pub fn percent(&self) -> i32 {
        self.link.as_ref().map_or(0, |(_, shared)| shared.percent.load(Relaxed))
    }

    pub fn step(&self) -> i32 {
        level::step(self.percent())
    }

    pub fn is_talking(&self) -> bool {
        self.link.as_ref().is_some_and(|(_, shared)| shared.is_talking.load(Relaxed))
    }

    /// Whether another user can be heard right now.
    pub fn hears(&self, user: &str) -> bool {
        self.link.as_ref().is_some_and(|(_, shared)| shared.talking.lock().unwrap().contains(user))
    }

    /// Milliseconds to the service and back for sound; 0 without a connection.
    pub fn round_trip(&self) -> u32 {
        self.link.as_ref().map_or(0, |(_, shared)| shared.round_trip.load(Relaxed))
    }

    /// How often the connection that sends the user's voice broke since the program started.
    pub fn breaks(&self) -> u32 {
        self.link.as_ref().map_or(0, |(_, shared)| shared.breaks.load(Relaxed))
    }

    fn send(&self, command: Command) {
        if let Some((commands, _)) = &self.link {
            let _ = commands.send(command);
        }
    }
}

fn run(commands: &Receiver<Command>, mut engine: Engine) {
    loop {
        // Without a connection there is nothing to look after.
        let command = if engine.is_connected() { commands.recv_timeout(CHECK_EVERY) } else { commands.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        match command {
            Ok(command) => engine.obey(command),
            Err(RecvTimeoutError::Timeout) => engine.check(),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Where the user's sound goes: nowhere, or to the channel.
type Outlet = Arc<Mutex<Option<Box<dyn FnMut(&[Frame; BLOCK]) + Send>>>>;

/// Holds the devices and the connections, on a thread of its own.
struct Engine {
    shared: Arc<Shared>,
    hardware: Hardware,
    wanted: Wanted,
    microphone: Option<Microphone>,
    /// What the computer plays, while it is mixed in.
    computer: Option<Line>,
    outlet: Outlet,
    mixer: Arc<Mixer>,
    speaker: Option<Line>,
    #[cfg(feature = "voice")]
    room: Option<room::Room>,
}

impl Engine {
    fn new(shared: Arc<Shared>, hardware: Hardware) -> Self {
        Self {
            mixer: Arc::new(Mixer::new(shared.clone())),
            shared,
            hardware,
            wanted: Wanted::default(),
            microphone: None,
            computer: None,
            outlet: Default::default(),
            speaker: None,
            #[cfg(feature = "voice")]
            room: None,
        }
    }

    fn obey(&mut self, command: Command) {
        match command {
            Command::Want(wanted) => self.want(wanted),
            Command::Enter { asker, channel, me, speakers } => self.enter(asker, channel, &me, speakers.as_deref()),
            Command::Leave => self.leave(),
            Command::Add(speaker) => self.add(&speaker),
            Command::Remove { producer } => self.remove(&producer),
        }
        self.tend_speaker();
    }

    fn want(&mut self, new: Wanted) {
        let old = std::mem::replace(&mut self.wanted, new.clone());
        if (Wanted { speaker: old.speaker.clone(), bitrate: old.bitrate, is_mixing: old.is_mixing, ..new.clone() }) != old {
            self.mixer.set_echo(None);
            self.computer = None;
            self.microphone = None;
            if new.is_taken {
                self.open_microphone();
            }
        }
        self.mix(new.is_mixing);
        if old.speaker != new.speaker {
            self.speaker = None;
        }
        self.change_sending(&old);
    }

    fn open_microphone(&mut self) {
        match Microphone::open(&self.hardware, &self.wanted, self.shared.clone(), self.outlet.clone()) {
            Ok(microphone) => {
                self.mixer.set_echo(self.wanted.has_echo_cancellation.then(|| microphone.inlet()));
                self.microphone = Some(microphone);
            }
            Err(error) => eprintln!("the microphone cannot be used: {error}"),
        }
    }

    /// The sound of the computer goes the way of the microphone.
    fn mix(&mut self, is_mixing: bool) {
        let Some(microphone) = self.microphone.as_ref().filter(|_| is_mixing) else {
            self.computer = None;
            return;
        };
        if self.computer.is_none() {
            let inlet = microphone.inlet();
            match devices::overhear(&self.hardware, move |frames| drop(inlet.send(Piece::Mixed(frames.to_vec())))) {
                Ok(computer) => self.computer = Some(computer),
                Err(error) => eprintln!("the sound of the computer cannot be mixed in: {error}"),
            }
        }
    }

    /// The speaker runs only while there is somebody to hear.
    fn tend_speaker(&mut self) {
        let has_talkers = !self.mixer.talkers.lock().unwrap().is_empty();
        if has_talkers && self.speaker.is_none() {
            let mixer = self.mixer.clone();
            match devices::play(&self.hardware, &self.wanted.speaker, move |frames| mixer.give(frames)) {
                Ok(speaker) => self.speaker = Some(speaker),
                Err(error) => eprintln!("the speaker cannot be used: {error}"),
            }
        } else if !has_talkers {
            self.speaker = None;
        }
    }
}

/// Without the connections there is no channel to talk to.
#[cfg(not(feature = "voice"))]
impl Engine {
    fn enter(&mut self, _: Asker, _: String, _: &str, _: Option<&[Speaker]>) {}
    fn leave(&mut self) {}
    fn add(&mut self, _: &Speaker) {}
    fn remove(&mut self, _: &str) {}
    fn change_sending(&mut self, _: &Wanted) {}
    fn check(&mut self) {}
    fn is_connected(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[track_caller]
    fn wait(what: &str, is_so: impl Fn() -> bool) {
        let start = Instant::now();
        while !is_so() {
            assert!(start.elapsed() < Duration::from_secs(3), "waited for {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_sound_of_the_computer_is_sent_only_while_mixing() {
        let sound = Arc::new(Pretend::default());
        let mut voice = Voice::start(&Context::default(), Hardware::Pretend(sound.clone()));
        let mut wanted = Wanted { is_taken: true, ..Default::default() };
        voice.want(wanted.clone());
        *sound.plays.lock().unwrap() = devices::melody(30.0);
        thread::sleep(Duration::from_millis(100));
        assert!(!voice.is_talking());
        for _ in 0..2 {
            wanted.is_mixing = true;
            voice.want(wanted.clone());
            wait("the sound of the computer", || voice.is_talking());
            wanted.is_mixing = false;
            voice.want(wanted.clone());
            wait("silence", || !voice.is_talking());
        }
        // Another microphone does not end the mixing.
        wanted.is_mixing = true;
        wanted.has_noise_cancellation = true;
        voice.want(wanted.clone());
        wait("the sound with another microphone", || voice.is_talking());
        wanted.is_taken = false;
        voice.want(wanted);
        wait("silence", || !voice.is_talking());
    }
}
