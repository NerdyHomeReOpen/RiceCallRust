//! How loud a sound is and whether someone speaks, measured as the browser and the current App do it.

/// How many moments are looked at together: `fftSize` of the App.
const WINDOW: usize = 2048;

/// The last moments of a sound.
pub struct Meter {
    squares: [f32; WINDOW],
    place: usize,
}

impl Default for Meter {
    fn default() -> Self {
        Self { squares: [0.0; WINDOW], place: 0 }
    }
}

impl Meter {
    pub fn add(&mut self, frames: &[[f32; 2]]) {
        for [left, right] in frames {
            // The browser hands out bytes, where 128 is silence.
            let byte = (128.0 * (1.0 + f32::midpoint(*left, *right))).floor().clamp(0.0, 255.0);
            let value = (byte - 128.0) / 128.0;
            self.squares[self.place] = value * value;
            self.place = (self.place + 1) % WINDOW;
        }
    }

    /// 0 is silence and 1 the loudest there is.
    pub fn loudness(&self) -> f32 {
        (self.squares.iter().sum::<f32>() / WINDOW as f32).sqrt()
    }

    /// Whether there is something to hear. A rest of the decoder is not: single moments in silence that are one step of a byte away from it.
    /// Of a real sound, however soft, about every second moment is, which makes it more than twice as loud as this.
    pub fn is_heard(&self) -> bool {
        const REST: f32 = 0.002;
        self.loudness() > REST
    }

    /// The loudness for the bar of the microphone, from -1 to 100.
    pub fn percent(&self) -> i32 {
        ((self.loudness() / 0.5 * 100.0).round() as i32 - 1).min(100)
    }
}

/// The picture of the microphone that rises with the voice, 0 to 9.
pub fn step(percent: i32) -> i32 {
    ((percent + 9).div_euclid(10) - 1).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After a lost connection the decoder gives such a rest for some seconds while the other one is silent.
    #[test]
    fn what_a_decoder_leaves_in_silence_is_not_a_voice() {
        const STEP: f32 = 1.0 / 32_768.0;
        let mut meter = Meter::default();
        let rest: Vec<[f32; 2]> = (0..WINDOW).map(|place| if place % 480 < 5 { [-2.0 * STEP; 2] } else { [0.0; 2] }).collect();
        meter.add(&rest);
        assert!(meter.loudness() > 0.0 && !meter.is_heard());
        // The softest sound that goes up and down.
        let soft: Vec<[f32; 2]> = (0..WINDOW).map(|place| [if place % 100 < 50 { STEP } else { -STEP }; 2]).collect();
        meter.add(&soft);
        assert!(meter.is_heard());
    }

    fn tone(loudness: f32) -> Meter {
        let mut meter = Meter::default();
        let frames: Vec<[f32; 2]> = (0..4800).map(|index| [(index as f32 * 0.1).sin() * loudness; 2]).collect();
        meter.add(&frames);
        meter
    }

    #[test]
    fn silence_is_below_every_threshold() {
        assert_eq!(Meter::default().percent(), -1);
        assert_eq!(tone(0.0).loudness(), 0.0);
    }

    #[test]
    fn loud_sounds_reach_the_top() {
        // A full tone has a loudness of 0.707, more than the bar can show.
        assert_eq!(tone(1.0).percent(), 100);
        assert!((68..=71).contains(&tone(0.5).percent()), "{}", tone(0.5).percent());
        assert!((6..=8).contains(&tone(0.055).percent()), "{}", tone(0.055).percent());
    }

    #[test]
    fn old_moments_are_forgotten() {
        let mut meter = tone(1.0);
        meter.add(&[[0.0; 2]; WINDOW]);
        assert_eq!(meter.percent(), -1);
    }

    #[test]
    fn the_picture_has_ten_steps() {
        let steps = [-1, 0, 1, 10, 11, 20, 91, 100].map(step);
        assert_eq!(steps, [0, 0, 0, 0, 1, 1, 9, 9]);
    }
}
