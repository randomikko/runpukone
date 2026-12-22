//! The 8 synthesized voices.

mod clap;
mod cowbell;
mod dsp;
mod hat;
mod kick;
mod rimshot;
mod snare;
mod tom;

use crate::{CLOSED_HAT, DEFAULT_VELOCITY, OPEN_HAT, TRACKS};
use clap::Clap;
use cowbell::Cowbell;
use dsp::{Decay, Noise};
use hat::{ClosedHat, OpenHat};
use kick::Kick;
use rimshot::Rimshot;
use snare::Snare;
use tom::Tom;

/// One strike of a voice, from its attack until it has died away.
trait Sound: Copy + Send + 'static {
    fn new(sample_rate: f64, noise: Noise) -> Self;
    fn next_sample(&mut self) -> f64;
    fn is_over(&self) -> bool;
}

/// All 8 voices, in track order.
pub(crate) struct Voices([Box<dyn Voice>; TRACKS]);

impl Voices {
    pub fn new(sample_rate: f64) -> Self {
        // The levels balance the voices, which differ in raw loudness, and keep
        // a busy beat below 1.
        Self([
            Struck::<Kick>::boxed(0.6, 1, sample_rate),
            Struck::<Snare>::boxed(0.4, 2, sample_rate),
            Struck::<Clap>::boxed(0.32, 3, sample_rate),
            Struck::<ClosedHat>::boxed(0.22, 4, sample_rate),
            Struck::<OpenHat>::boxed(0.22, 5, sample_rate),
            Struck::<Tom>::boxed(0.38, 6, sample_rate),
            Struck::<Rimshot>::boxed(0.24, 7, sample_rate),
            Struck::<Cowbell>::boxed(0.12, 8, sample_rate),
        ])
    }

    pub fn strike(&mut self, track: usize, velocity: u8) {
        if track == CLOSED_HAT {
            self.0[OPEN_HAT].cut_off();
        }
        self.0[track].strike(gain(velocity));
    }

    pub fn next_sample(&mut self) -> f64 {
        self.0.iter_mut().map(|voice| voice.next_sample()).sum()
    }
}

/// How much louder or quieter a velocity is than the default one. Loudness
/// follows the square of velocity, which makes 127 an accent of about 4 dB.
fn gain(velocity: u8) -> f64 {
    (f64::from(velocity) / f64::from(DEFAULT_VELOCITY)).powi(2)
}

trait Voice: Send {
    fn strike(&mut self, gain: f64);
    /// Ends the sound quickly, but not so abruptly that it clicks.
    fn cut_off(&mut self);
    fn next_sample(&mut self) -> f64;
}

struct Struck<S> {
    sample_rate: f64,
    level: f64,
    noise: Noise,
    /// The latest strike and its gain.
    current: Option<(S, f64)>,
    /// Whether `current` has yet to give its first sample.
    unheard: bool,
    /// Strikes that were cut off, newest first, fading out so they don't
    /// click. A fade is over in 17 ms, so there are rarely two at once.
    fading: [Option<(S, Decay)>; 3],
}

impl<S: Sound> Struck<S> {
    fn boxed(level: f64, seed: u64, sample_rate: f64) -> Box<dyn Voice> {
        Box::new(Self {
            sample_rate,
            level,
            noise: Noise::new(seed, sample_rate),
            current: None,
            unheard: false,
            fading: [None; 3],
        })
    }
}

impl<S: Sound> Voice for Struck<S> {
    fn strike(&mut self, gain: f64) {
        self.cut_off();
        self.current = Some((S::new(self.sample_rate, self.noise.split()), gain));
        self.unheard = true;
    }

    fn cut_off(&mut self) {
        if let Some((old, gain)) = self.current.take()
            && !self.unheard
        {
            self.fading.rotate_right(1);
            self.fading[0] = Some((old, Decay::new(gain, 0.0015, self.sample_rate)));
        }
    }

    fn next_sample(&mut self) -> f64 {
        self.unheard = false;
        let mut sum = 0.0;
        if let Some((sound, gain)) = &mut self.current {
            sum += sound.next_sample() * *gain;
            if sound.is_over() {
                self.current = None;
            }
        }
        for slot in &mut self.fading {
            if let Some((sound, fade)) = slot {
                sum += sound.next_sample() * fade.next();
                if sound.is_over() || fade.is_silent() {
                    *slot = None;
                }
            }
        }
        sum * self.level
    }
}
