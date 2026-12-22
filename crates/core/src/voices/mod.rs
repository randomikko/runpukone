//! The 8 synthesized voices.

mod clap;
mod cowbell;
mod dsp;
mod hat;
mod kick;
mod rimshot;
mod snare;
mod tom;

use crate::glide::Glide;
use crate::kit::{KNOBS, Kit, VoiceSettings};
use crate::{DEFAULT_VELOCITY, TRACKS};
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
    /// Called before the first sample, and again whenever a knob moves.
    fn set_knobs(&mut self, knobs: &VoiceSettings, sample_rate: f64);
    fn next_sample(&mut self) -> f64;
    fn is_over(&self) -> bool;
}

/// All 8 voices, in track order.
pub(crate) struct Voices([Box<dyn Voice>; TRACKS]);

impl Voices {
    pub fn new(sample_rate: f64, kit: &Kit) -> Self {
        // The levels balance the voices, which differ in raw loudness, and keep
        // a busy beat below 1.
        Self([
            Struck::<Kick>::boxed(0.6, 1, sample_rate, kit.voice(0)),
            Struck::<Snare>::boxed(0.4, 2, sample_rate, kit.voice(1)),
            Struck::<Clap>::boxed(0.32, 3, sample_rate, kit.voice(2)),
            Struck::<ClosedHat>::boxed(0.22, 4, sample_rate, kit.voice(3)),
            Struck::<OpenHat>::boxed(0.22, 5, sample_rate, kit.voice(4)),
            Struck::<Tom>::boxed(0.38, 6, sample_rate, kit.voice(5)),
            Struck::<Rimshot>::boxed(0.24, 7, sample_rate, kit.voice(6)),
            Struck::<Cowbell>::boxed(0.12, 8, sample_rate, kit.voice(7)),
        ])
    }

    pub fn strike(&mut self, track: usize, velocity: u8) {
        self.0[track].strike(gain(velocity));
    }

    pub fn cut_off(&mut self, track: usize) {
        self.0[track].cut_off();
    }

    /// Whether a sound that has already been heard is still going on.
    pub fn is_ringing(&self, track: usize) -> bool {
        self.0[track].is_ringing()
    }

    /// Turns a voice's knobs, for a sound that is ringing as well as for later
    /// ones.
    pub fn set_knobs(&mut self, track: usize, knobs: &VoiceSettings) {
        self.0[track].set_knobs(knobs);
    }

    /// The next sample of each voice.
    pub fn next_samples(&mut self) -> [f64; TRACKS] {
        std::array::from_fn(|track| self.0[track].next_sample())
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
    fn is_ringing(&self) -> bool;
    fn set_knobs(&mut self, knobs: &VoiceSettings);
    fn next_sample(&mut self) -> f64;
}

struct Struck<S> {
    sample_rate: f64,
    level: f64,
    knobs: Glide<KNOBS>,
    noise: Noise,
    /// The latest strike and its gain.
    current: Option<(S, f64)>,
    /// Whether `current` has yet to give its first sample.
    unheard: bool,
    /// Strikes that were cut off, newest first, fading out so they don't
    /// click. A fade is over in 18 ms and the fastest ratchet strikes every
    /// 4.7 ms, so there are at most four at once.
    fading: [Option<(S, Decay)>; 4],
}

impl<S: Sound> Struck<S> {
    fn boxed(level: f64, seed: u64, sample_rate: f64, knobs: &VoiceSettings) -> Box<dyn Voice> {
        Box::new(Self {
            sample_rate,
            level,
            knobs: Glide::new(knobs.0, sample_rate),
            noise: Noise::new(seed, sample_rate),
            current: None,
            unheard: false,
            fading: [None; 4],
        })
    }
}

impl<S: Sound> Struck<S> {
    fn pass_on_knobs(&mut self) {
        let knobs = VoiceSettings(self.knobs.now());
        let fading = self.fading.iter_mut().flatten().map(|(sound, _)| sound);
        let current = self.current.iter_mut().map(|(sound, _)| sound);
        for sound in current.chain(fading) {
            sound.set_knobs(&knobs, self.sample_rate);
        }
    }
}

impl<S: Sound> Voice for Struck<S> {
    fn strike(&mut self, gain: f64) {
        self.cut_off();
        let mut sound = S::new(self.sample_rate, self.noise.split());
        sound.set_knobs(&VoiceSettings(self.knobs.now()), self.sample_rate);
        self.current = Some((sound, gain));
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

    fn is_ringing(&self) -> bool {
        (self.current.is_some() && !self.unheard) || self.fading.iter().any(Option::is_some)
    }

    fn set_knobs(&mut self, knobs: &VoiceSettings) {
        if self.is_ringing() {
            self.knobs.go_to(knobs.0);
        } else {
            self.knobs.jump_to(knobs.0);
            self.pass_on_knobs();
        }
    }

    fn next_sample(&mut self) -> f64 {
        if self.knobs.advance() {
            self.pass_on_knobs();
        }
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
