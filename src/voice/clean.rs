//! Takes the echo of the speaker and the noise of the room out of what the microphone hears.
//!
//! libwebrtc does the work, the same as in the current App. Without the feature `voice` the sound stays as it is.

#[cfg(feature = "voice")]
pub use with::Cleaner;
#[cfg(not(feature = "voice"))]
pub use without::Cleaner;

#[cfg(feature = "voice")]
mod with {
    use libwebrtc::native::apm::AudioProcessingModule;

    use super::super::{
        Frame,
        devices::{BLOCK, RATE},
        sfu::{CHANNELS, from_samples, to_samples},
    };

    pub struct Cleaner {
        /// Not there when neither is wanted.
        module: Option<AudioProcessingModule>,
    }

    impl Cleaner {
        pub fn new(has_echo_cancellation: bool, has_noise_cancellation: bool) -> Self {
            let is_wanted = has_echo_cancellation || has_noise_cancellation;
            // The current App never lets the browser change the volume by itself.
            Self { module: is_wanted.then(|| AudioProcessingModule::new(has_echo_cancellation, false, has_echo_cancellation, has_noise_cancellation)) }
        }

        pub fn clean(&mut self, block: &mut [Frame; BLOCK]) {
            let Some(module) = &mut self.module else { return };
            let mut samples = to_samples(block);
            if module.process_stream(&mut samples, RATE as i32, CHANNELS as i32).is_ok() {
                from_samples(&samples, block);
            }
        }

        /// Learns what the speaker plays.
        pub fn played(&mut self, block: &[Frame; BLOCK]) {
            if let Some(module) = &mut self.module {
                let _ = module.process_reverse_stream(&mut to_samples(block), RATE as i32, CHANNELS as i32);
            }
        }
    }
}

#[cfg(not(feature = "voice"))]
mod without {
    use super::super::{Frame, devices::BLOCK};

    pub struct Cleaner;

    impl Cleaner {
        pub fn new(_: bool, _: bool) -> Self {
            Self
        }

        pub fn clean(&mut self, _: &mut [Frame; BLOCK]) {}

        pub fn played(&mut self, _: &[Frame; BLOCK]) {}
    }
}

#[cfg(all(test, feature = "voice"))]
mod tests {
    use super::{
        super::{Frame, devices::BLOCK},
        *,
    };

    /// A noise that is the same in every run.
    fn noise(loudness: f32) -> impl FnMut() -> f32 {
        let mut state = 1_u32;
        move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((state >> 16) as f32 / 32_768.0 - 1.0) * loudness
        }
    }

    /// How loud the last second is after and before the cleaning, in decibels.
    fn change(mut cleaner: Cleaner, heard: &[Frame], played: &[Frame]) -> f32 {
        let (mut before, mut after) = (0.0, 0.0);
        let blocks = heard.as_chunks::<BLOCK>().0;
        for (index, (heard, played)) in blocks.iter().zip(played.as_chunks::<BLOCK>().0).enumerate() {
            let mut block = *heard;
            cleaner.played(played);
            cleaner.clean(&mut block);
            if index + 100 >= blocks.len() {
                let power = |block: &[Frame]| block.iter().map(|frame| frame[0] * frame[0]).sum::<f32>();
                before += power(heard);
                after += power(&block);
            }
        }
        10.0 * (after.max(1e-9) / before).log10()
    }

    #[test]
    fn the_sound_of_the_speaker_does_not_come_back() {
        let mut noise = noise(0.3);
        // Comes and goes like speech, four times per second.
        let played: Vec<Frame> = (0..48_000 * 6).map(|index| [noise() * (0.5 + 0.5 * (index as f32 / 1_910.0).sin()); 2]).collect();
        // The microphone hears it quieter and 40 ms later.
        let heard: Vec<Frame> = (0..played.len()).map(|index| index.checked_sub(1_920).map_or([0.0; 2], |index| played[index].map(|side| side * 0.4))).collect();
        let (with, without) = (change(Cleaner::new(true, false), &heard, &played), change(Cleaner::new(false, false), &heard, &played));
        assert!(with < -20.0, "{with} dB");
        assert_eq!(without, 0.0);
    }

    #[test]
    fn a_steady_noise_gets_quieter() {
        let mut noise = noise(0.05);
        let heard: Vec<Frame> = (0..48_000 * 4).map(|_| [noise(); 2]).collect();
        let change = change(Cleaner::new(false, true), &heard, &vec![[0.0; 2]; heard.len()]);
        assert!(change < -8.0, "{change} dB");
    }
}
