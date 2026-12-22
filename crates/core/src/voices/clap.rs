use super::Sound;
use super::dsp::{Decay, Filter, Noise};

/// Bursts of filtered noise, one per hand, and a tail like a small room.
#[derive(Clone, Copy)]
pub(crate) struct Clap {
    sample_rate: f64,
    noise: Noise,
    palm: Filter,
    rumble_cut: Filter,
    hand: Decay,
    tail: Decay,
    /// Samples since the clap began.
    age: u32,
    hands_left: u32,
}

impl Clap {
    const HANDS: u32 = 4;
    /// Seconds from one hand to the next.
    const SPREAD: f64 = 0.010;

    fn next_hand(sample_rate: f64) -> Decay {
        Decay::new(2.2, 0.0025, sample_rate)
    }
}

impl Sound for Clap {
    fn new(sample_rate: f64, noise: Noise) -> Self {
        Self {
            sample_rate,
            noise,
            palm: Filter::new(1100.0, 1.6, sample_rate),
            rumble_cut: Filter::new(700.0, 0.7, sample_rate),
            hand: Self::next_hand(sample_rate),
            tail: Decay::new(0.0, 0.055, sample_rate),
            age: 0,
            hands_left: Self::HANDS - 1,
        }
    }

    fn next_sample(&mut self) -> f64 {
        self.age += 1;
        let hands_begun = Self::HANDS - self.hands_left;
        if self.hands_left > 0
            && f64::from(self.age) >= f64::from(hands_begun) * Self::SPREAD * self.sample_rate
        {
            self.hands_left -= 1;
            self.hand = Self::next_hand(self.sample_rate);
            if self.hands_left == 0 {
                self.tail = Decay::new(0.9, 0.055, self.sample_rate);
            }
        }
        let loudness = self.hand.next() + self.tail.next();
        let slap = self.palm.next(self.noise.next()).band;
        self.rumble_cut.next(slap).high * loudness
    }

    fn is_over(&self) -> bool {
        self.hands_left == 0 && self.hand.is_silent() && self.tail.is_silent()
    }
}
