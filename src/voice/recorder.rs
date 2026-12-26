//! Writes what the user hears and says into a WAV file while it happens.

use std::{
    fs::File,
    io::{BufWriter, Seek, SeekFrom, Write},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread,
    time::{Duration, Instant},
};

use super::Frame;

/// Frames per millisecond.
const RATE: u64 = 48;
/// Sound is written once it is this old (in frames): until then the other source may still add to it.
const LATE: u64 = 300 * RATE;
/// A source that is further than this away from the clock begins anew.
const APART: u64 = 100 * RATE;

/// The two sources, which run and pause as they like.
#[derive(Clone, Copy)]
pub enum Source {
    Microphone,
    Speaker,
}

pub struct Piece {
    source: Source,
    frames: Vec<Frame>,
    end: Instant,
}

/// Gives sound to the recorder; the file is complete when this is dropped.
#[derive(Clone)]
pub struct Tape(Sender<Piece>);

impl Tape {
    pub fn start(file: File) -> std::io::Result<Self> {
        let (pieces, inbox) = channel();
        let recorder = Recorder::new(BufWriter::new(file), Instant::now())?;
        thread::Builder::new().name("recorder".into()).spawn(move || {
            if let Err(error) = recorder.run(&inbox) {
                eprintln!("the recording stops: {error}");
            }
        })?;
        Ok(Self(pieces))
    }

    pub fn add(&self, source: Source, frames: &[Frame]) {
        let _ = self.0.send(Piece { source, frames: frames.to_vec(), end: Instant::now() });
    }
}

struct Recorder<W> {
    file: W,
    start: Instant,
    /// How many frames are in the file.
    written: u64,
    /// What comes after them, not complete yet.
    waiting: Vec<Frame>,
    /// Where the next sound of each source goes.
    next: [u64; 2],
}

impl<W: Write + Seek> Recorder<W> {
    fn new(mut file: W, start: Instant) -> std::io::Result<Self> {
        file.write_all(&header(0))?;
        Ok(Self { file, start, written: 0, waiting: Vec::new(), next: [0; 2] })
    }

    fn run(mut self, pieces: &Receiver<Piece>) -> std::io::Result<()> {
        loop {
            match pieces.recv_timeout(Duration::from_millis(500)) {
                Ok(piece) => self.add(piece),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return self.write_until(self.place(Instant::now())),
            }
            // Now and then is enough, and the file is whole even when the program does not end well.
            let old = self.place(Instant::now()).saturating_sub(LATE);
            if old >= self.written + 500 * RATE {
                self.write_until(old)?;
            }
        }
    }

    fn place(&self, time: Instant) -> u64 {
        time.saturating_duration_since(self.start).as_micros() as u64 * RATE / 1000
    }

    fn add(&mut self, piece: Piece) {
        let start = self.place(piece.end).saturating_sub(piece.frames.len() as u64);
        let next = &mut self.next[piece.source as usize];
        if next.abs_diff(start) > APART {
            *next = start;
        }
        // What is in the file already cannot be changed.
        let from = (*next).max(self.written);
        *next = from + piece.frames.len() as u64;
        let from = (from - self.written) as usize;
        let to = from + piece.frames.len();
        if self.waiting.len() < to {
            self.waiting.resize(to, [0.0; 2]);
        }
        for (sum, frame) in self.waiting[from..to].iter_mut().zip(&piece.frames) {
            *sum = [sum[0] + frame[0], sum[1] + frame[1]];
        }
    }

    /// Writes everything up to this place, with silence where nothing was heard.
    fn write_until(&mut self, place: u64) -> std::io::Result<()> {
        let count = place.saturating_sub(self.written) as usize;
        let ready = self.waiting.len().min(count);
        let silence = std::iter::repeat_n([0.0; 2], count - ready);
        for frame in self.waiting.drain(..ready).chain(silence) {
            for side in frame {
                self.file.write_all(&((side.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).to_le_bytes())?;
            }
        }
        self.written += count as u64;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header(self.written))?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.flush()
    }
}

/// The start of a WAV file with so many frames of 16 bits and two sides.
fn header(frames: u64) -> [u8; 44] {
    let bytes = u32::try_from(frames * 4).unwrap_or(u32::MAX - 36);
    let rate = RATE as u32 * 1000;
    let mut header = [0; 44];
    let parts: [(usize, &[u8]); 13] = [
        (0, b"RIFF"),
        (4, &(36 + bytes).to_le_bytes()),
        (8, b"WAVE"),
        (12, b"fmt "),
        (16, &16_u32.to_le_bytes()),
        (20, &1_u16.to_le_bytes()),
        (22, &2_u16.to_le_bytes()),
        (24, &rate.to_le_bytes()),
        (28, &(rate * 4).to_le_bytes()),
        (32, &4_u16.to_le_bytes()),
        (34, &16_u16.to_le_bytes()),
        (36, b"data"),
        (40, &bytes.to_le_bytes()),
    ];
    for (at, part) in parts {
        header[at..at + part.len()].copy_from_slice(part);
    }
    header
}

/// The sound of a file that was recorded here.
#[cfg(test)]
pub fn read(file: &[u8]) -> Vec<Frame> {
    let count = u32::from_le_bytes(file[40..44].try_into().unwrap()) as usize / 4;
    assert_eq!((&file[..4], &file[8..16], file.len()), (&b"RIFF"[..], &b"WAVEfmt "[..], 44 + count * 4));
    let side = |bytes: &[u8]| f32::from(i16::from_le_bytes([bytes[0], bytes[1]])) / f32::from(i16::MAX);
    file[44..].as_chunks::<4>().0.iter().map(|frame| [side(&frame[..2]), side(&frame[2..])]).collect()
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn both_sources_are_together_in_the_file_at_their_time() {
        let start = Instant::now();
        let mut recorder = Recorder::new(Cursor::new(Vec::new()), start).unwrap();
        // 10 ms pieces: the microphone from 1.0 s on, the speaker from 1.5 s to 2.0 s, each a little early or late.
        for index in 100..300_u64 {
            let end = |late: u64| start + Duration::from_millis(index * 10 + 10 + late);
            recorder.add(Piece { source: Source::Microphone, frames: vec![[0.25, 0.0]; 480], end: end(index % 3) });
            if (150..200).contains(&index) {
                recorder.add(Piece { source: Source::Speaker, frames: vec![[0.25, 0.5]; 480], end: end(index % 7) });
            }
            if index % 50 == 0 {
                recorder.write_until((index - 30) * 480).unwrap();
            }
        }
        recorder.write_until(4 * 48_000).unwrap();
        let sound = read(recorder.file.get_ref());
        assert_eq!(sound.len(), 4 * 48_000);
        let at = |milliseconds: usize| sound[milliseconds * 48].map(|side| (side * 100.0).round());
        assert_eq!([at(500), at(1100), at(1400)], [[0.0, 0.0], [25.0, 0.0], [25.0, 0.0]]);
        assert_eq!([at(1600), at(1900)], [[50.0, 50.0]; 2]);
        assert_eq!([at(2100), at(2900), at(3100), at(3900)], [[25.0, 0.0], [25.0, 0.0], [0.0, 0.0], [0.0, 0.0]]);
        // Nothing is missing between the pieces.
        assert!(sound[48 * 1010..48 * 2990].iter().all(|frame| frame[0] > 0.2));
    }
}
