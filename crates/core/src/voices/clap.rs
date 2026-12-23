use super::dsp::{Decay, Filter, Noise};
use super::{Sound, Synth};
use crate::kit::{Knob, VoiceSettings};

/// Bursts of filtered noise, one per hand, and a tail like a small room.
#[derive(Clone, Copy)]
pub(crate) struct Clap {
    sample_rate: f64,
    noise: Noise,
    palm: Filter,
    rumble_cut: Filter,
    hand: Decay,
    tail: Decay,
    tail_seconds: f64,
    /// Seconds from one hand to the next.
    spread: f64,
    /// Samples since the clap began.
    age: u32,
    hands_left: u32,
}

impl Clap {
    const HANDS: u32 = 4;
    /// Seconds from one hand to the next, normally.
    const SPREAD: f64 = 0.010;
    const TAIL_RING: f64 = 0.055;
    const PALM_HZ: f64 = 1100.0;
    const RUMBLE_HZ: f64 = 700.0;

    fn next_hand(sample_rate: f64) -> Decay {
        Decay::new(2.2, 0.0025, sample_rate)
    }
}

impl Synth for Clap {
    fn new(sample_rate: f64, noise: Noise) -> Self {
        Self {
            sample_rate,
            noise,
            palm: Filter::new(Self::PALM_HZ, 1.6, sample_rate),
            rumble_cut: Filter::new(Self::RUMBLE_HZ, 0.7, sample_rate),
            hand: Self::next_hand(sample_rate),
            tail: Decay::new(0.0, Self::TAIL_RING, sample_rate),
            tail_seconds: Self::TAIL_RING,
            spread: Self::SPREAD,
            age: 0,
            hands_left: Self::HANDS - 1,
        }
    }
}

impl Sound for Clap {
    fn set_knobs(&mut self, knobs: &VoiceSettings, sample_rate: f64) {
        self.tail_seconds = Self::TAIL_RING * knobs.stretch();
        self.tail.set_seconds(self.tail_seconds, sample_rate);
        self.spread = Self::SPREAD * knobs.amount(Knob::Spread);
        self.palm
            .set_cutoff(Self::PALM_HZ * knobs.tuning(), sample_rate);
        self.rumble_cut
            .set_cutoff(Self::RUMBLE_HZ * knobs.tuning(), sample_rate);
    }

    fn next_sample(&mut self) -> f64 {
        self.age += 1;
        let hands_begun = Self::HANDS - self.hands_left;
        if self.hands_left > 0
            && f64::from(self.age) >= f64::from(hands_begun) * self.spread * self.sample_rate
        {
            self.hands_left -= 1;
            self.hand = Self::next_hand(self.sample_rate);
            if self.hands_left == 0 {
                self.tail = Decay::new(0.9, self.tail_seconds, self.sample_rate);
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
