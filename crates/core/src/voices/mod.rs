//! The 8 voices: synthesized, or each playing a sample in place of that.

mod clap;
mod cowbell;
mod dsp;
mod hat;
mod kick;
mod rimshot;
mod sampler;
mod snare;
mod tom;

use crate::glide::Glide;
use crate::kit::{KNOBS, Kit, TrackSound, VoiceSettings};
use crate::{DEFAULT_VELOCITY, TRACKS};
use clap::Clap;
use cowbell::Cowbell;
use dsp::{Decay, Noise};
use hat::{ClosedHat, OpenHat};
use kick::Kick;
use rimshot::Rimshot;
use sampler::Sampler;
use snare::Snare;
use tom::Tom;

/// One strike of a voice, from its attack until it has died away.
trait Sound: Send + 'static {
    /// Called before the first sample, and again whenever a knob moves.
    fn set_knobs(&mut self, knobs: &VoiceSettings, sample_rate: f64);
    fn next_sample(&mut self) -> f64;
    fn is_over(&self) -> bool;
}

/// A sound made from nothing but its knobs.
trait Synth: Sound {
    fn new(sample_rate: f64, noise: Noise) -> Self;
}

/// All 8 voices, in track order.
pub(crate) struct Voices([TrackVoice; TRACKS]);

struct TrackVoice {
    synth: Box<dyn Voice>,
    /// Takes the place of `synth` while it has a sample.
    sampler: Sampler,
}

impl Voices {
    pub fn new(sample_rate: f64, kit: &Kit) -> Self {
        // The levels balance the voices, which differ in raw loudness, and keep
        // a busy beat below 1.
        let synths = [
            Struck::<Kick>::boxed(0.6, 1, sample_rate, kit.synth(0)),
            Struck::<Snare>::boxed(0.4, 2, sample_rate, kit.synth(1)),
            Struck::<Clap>::boxed(0.32, 3, sample_rate, kit.synth(2)),
            Struck::<ClosedHat>::boxed(0.22, 4, sample_rate, kit.synth(3)),
            Struck::<OpenHat>::boxed(0.22, 5, sample_rate, kit.synth(4)),
            Struck::<Tom>::boxed(0.38, 6, sample_rate, kit.synth(5)),
            Struck::<Rimshot>::boxed(0.24, 7, sample_rate, kit.synth(6)),
            Struck::<Cowbell>::boxed(0.12, 8, sample_rate, kit.synth(7)),
        ];
        let mut track = 0;
        Self(synths.map(|synth| {
            let sampler = Sampler::new(sample_rate, kit.sound(track).sampled());
            track += 1;
            TrackVoice { synth, sampler }
        }))
    }

    pub fn strike(&mut self, track: usize, velocity: u8) {
        let voice = &mut self.0[track];
        if !voice.sampler.strike(gain(velocity)) {
            voice.synth.strike(gain(velocity));
        }
    }

    pub fn cut_off(&mut self, track: usize) {
        self.0[track].synth.cut_off();
        self.0[track].sampler.cut_off();
    }

    /// Whether a sound that has already been heard is still going on.
    pub fn is_ringing(&self, track: usize) -> bool {
        self.0[track].synth.is_ringing() || self.0[track].sampler.is_ringing()
    }

    /// Turns a voice's knobs, for a sound that is ringing as well as for later
    /// ones. If the voice changes to a sample, to another one or back to being
    /// synthesized, what is ringing fades out.
    pub fn set(&mut self, track: usize, sound: &TrackSound) {
        let TrackVoice { synth, sampler } = &mut self.0[track];
        if sampler.set(sound.sampled()) {
            synth.cut_off();
        }
        synth.set_knobs(sound.synth());
    }

    /// The next sample of each voice.
    pub fn next_samples(&mut self) -> [f64; TRACKS] {
        std::array::from_fn(|track| {
            let TrackVoice { synth, sampler } = &mut self.0[track];
            synth.next_sample() + sampler.next_sample()
        })
    }
}

/// How much louder or quieter a velocity is than the default one. Loudness
/// follows the square of velocity, which makes 127 an accent of about 4 dB.
fn gain(velocity: u8) -> f64 {
    (f64::from(velocity) / f64::from(DEFAULT_VELOCITY)).powi(2)
}

trait Voice: Send {
    fn strike(&mut self, gain: f64);
    fn cut_off(&mut self);
    fn is_ringing(&self) -> bool;
    fn set_knobs(&mut self, knobs: &VoiceSettings);
    fn next_sample(&mut self) -> f64;
}

/// A synthesized voice.
struct Struck<S> {
    strikes: Strikes<S>,
    noise: Noise,
}

impl<S: Synth> Struck<S> {
    fn boxed(level: f64, seed: u64, sample_rate: f64, knobs: &VoiceSettings) -> Box<dyn Voice> {
        Box::new(Self {
            strikes: Strikes::new(level, sample_rate, knobs),
            noise: Noise::new(seed, sample_rate),
        })
    }
}

impl<S: Synth> Voice for Struck<S> {
    fn strike(&mut self, gain: f64) {
        let sound = S::new(self.strikes.sample_rate, self.noise.split());
        self.strikes.strike(sound, gain);
    }

    fn cut_off(&mut self) {
        self.strikes.cut_off();
    }

    fn is_ringing(&self) -> bool {
        self.strikes.is_ringing()
    }

    fn set_knobs(&mut self, knobs: &VoiceSettings) {
        self.strikes.set_knobs(knobs);
    }

    fn next_sample(&mut self) -> f64 {
        self.strikes.next_sample()
    }
}

/// The strikes of one voice that still sound: the latest, and those that it has
/// cut off.
struct Strikes<S> {
    sample_rate: f64,
    level: f64,
    knobs: Glide<KNOBS>,
    /// The latest strike and its gain.
    current: Option<(S, f64)>,
    /// Whether `current` has yet to give its first sample.
    unheard: bool,
    /// Strikes that were cut off, newest first, fading out so they don't
    /// click. A fade is over in 18 ms and the fastest ratchet strikes every
    /// 4.7 ms, so there are at most four at once.
    fading: [Option<(S, Decay)>; 4],
}

impl<S: Sound> Strikes<S> {
    fn new(level: f64, sample_rate: f64, knobs: &VoiceSettings) -> Self {
        Self {
            sample_rate,
            level,
            knobs: Glide::new(knobs.0, sample_rate),
            current: None,
            unheard: false,
            fading: [const { None }; 4],
        }
    }

    fn pass_on_knobs(&mut self) {
        let knobs = VoiceSettings(self.knobs.now());
        let fading = self.fading.iter_mut().flatten().map(|(sound, _)| sound);
        let current = self.current.iter_mut().map(|(sound, _)| sound);
        for sound in current.chain(fading) {
            sound.set_knobs(&knobs, self.sample_rate);
        }
    }

    fn strike(&mut self, mut sound: S, gain: f64) {
        self.cut_off();
        sound.set_knobs(&VoiceSettings(self.knobs.now()), self.sample_rate);
        self.current = Some((sound, gain));
        self.unheard = true;
    }

    /// Ends the sound quickly, but not so abruptly that it clicks.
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
        let ringing = self.is_ringing();
        self.knobs.set(knobs.0, ringing);
        if !ringing {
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
