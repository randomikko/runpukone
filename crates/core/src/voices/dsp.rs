//! The building blocks that the voices are made of.

use std::f64::consts::{PI, TAU};

/// Below this a sound is inaudible (-100 dB) and can end.
const SILENCE: f64 = 1e-5;

/// A value that shrinks towards zero.
#[derive(Clone, Copy)]
pub(crate) struct Decay {
    value: f64,
    factor: f64,
}

impl Decay {
    /// Starts at `value` and shrinks to 1/e of it every `seconds`.
    pub fn new(value: f64, seconds: f64, sample_rate: f64) -> Self {
        Self {
            value,
            factor: (-1.0 / (seconds * sample_rate)).exp(),
        }
    }

    /// Changes how fast it shrinks from here on.
    pub fn set_seconds(&mut self, seconds: f64, sample_rate: f64) {
        self.factor = (-1.0 / (seconds * sample_rate)).exp();
    }

    pub fn next(&mut self) -> f64 {
        let value = self.value;
        self.value *= self.factor;
        value
    }

    pub fn is_silent(&self) -> bool {
        self.value < SILENCE
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Sine {
    sample_rate: f64,
    /// In cycles, 0 to 1.
    phase: f64,
}

impl Sine {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            phase: 0.0,
        }
    }

    pub fn next(&mut self, hz: f64) -> f64 {
        self.phase = (self.phase + hz / self.sample_rate).fract();
        (self.phase * TAU).sin()
    }
}

/// White noise (xorshift64*) that peaks at 1 at 48 kHz. Higher sample rates
/// spread noise over more, inaudible, frequencies, so there it is made stronger
/// to keep the audible part as loud. Filter off the top before using it.
#[derive(Clone, Copy)]
pub(crate) struct Noise {
    state: u64,
    strength: f64,
}

impl Noise {
    /// `seed` must not be zero.
    pub fn new(seed: u64, sample_rate: f64) -> Self {
        Self {
            state: seed,
            strength: (sample_rate / 48_000.0).sqrt(),
        }
    }

    /// Splits off noise that differs from what this one goes on to give.
    pub fn split(&mut self) -> Self {
        self.next();
        Self {
            state: self.state.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
            ..*self
        }
    }

    pub fn next(&mut self) -> f64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        let bits = self.state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11;
        (bits as f64 / (1u64 << 52) as f64 - 1.0) * self.strength
    }
}

/// A two-pole filter that stays stable at any cutoff (a trapezoidal state
/// variable filter).
#[derive(Clone, Copy)]
pub(crate) struct Filter {
    g: f64,
    damping: f64,
    scale: f64,
    state: [f64; 2],
}

pub(crate) struct Filtered {
    pub low: f64,
    pub band: f64,
    pub high: f64,
}

impl Filter {
    pub fn new(hz: f64, resonance: f64, sample_rate: f64) -> Self {
        let mut filter = Self {
            g: 0.0,
            damping: 1.0 / resonance,
            scale: 1.0,
            state: [0.0; 2],
        };
        filter.set_cutoff(hz, sample_rate);
        filter
    }

    /// Moves the cutoff without disturbing the sound passing through.
    pub fn set_cutoff(&mut self, hz: f64, sample_rate: f64) {
        // Cutoffs at or above half the sample rate have no meaning.
        self.g = (PI * (hz / sample_rate).min(0.45)).tan();
        self.scale = 1.0 / (1.0 + self.g * (self.g + self.damping));
    }

    pub fn next(&mut self, input: f64) -> Filtered {
        let high = (input - (self.g + self.damping) * self.state[0] - self.state[1]) * self.scale;
        let band = self.g * high + self.state[0];
        let low = self.g * band + self.state[1];
        self.state = [self.g * high + band, self.g * band + low];
        Filtered { low, band, high }
    }
}

/// A square wave with rounded-off corners (PolyBLEP), so that its overtones
/// don't fold back into false notes at low sample rates.
#[derive(Clone, Copy)]
pub(crate) struct Square {
    /// In cycles, 0 to 1.
    phase: f64,
    step: f64,
}

impl Square {
    /// `phase` is where in its cycle the wave starts, 0 to 1.
    pub fn new(hz: f64, phase: f64, sample_rate: f64) -> Self {
        Self {
            phase,
            step: hz / sample_rate,
        }
    }

    /// Changes pitch, carrying on from the same point in the wave.
    pub fn set_hz(&mut self, hz: f64, sample_rate: f64) {
        self.step = hz / sample_rate;
    }

    pub fn next(&mut self) -> f64 {
        self.phase = (self.phase + self.step).fract();
        let square = if self.phase < 0.5 { 1.0 } else { -1.0 };
        square + self.corner(self.phase) - self.corner((self.phase + 0.5).fract())
    }

    /// The correction near an upward jump at phase 0.
    fn corner(&self, phase: f64) -> f64 {
        if phase < self.step {
            let t = phase / self.step;
            2.0 * t - t * t - 1.0
        } else if phase > 1.0 - self.step {
            let t = (phase - 1.0) / self.step;
            t * t + 2.0 * t + 1.0
        } else {
            0.0
        }
    }
}
