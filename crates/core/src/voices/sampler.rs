use std::sync::Arc;

use super::dsp::Decay;
use super::{Sound, Strikes};
use crate::kit::{Knob, Sampled, VoiceSettings};
use crate::sample::{self, Sample};

/// How loud a sample is at the normal level, which puts it among the
/// synthesized voices.
const LEVEL: f64 = 0.5;

/// Plays a track's sample, if it has one.
///
/// Letting go of a sample here never frees it: the controller keeps it until
/// nobody else does.
pub(super) struct Sampler {
    strikes: Strikes<Playing>,
    sample: Option<Arc<Sample>>,
}

impl Sampler {
    pub fn new(sample_rate: f64, sampled: Option<&Sampled>) -> Self {
        let settings = sampled.map_or(VoiceSettings::EMPTY, |sampled| sampled.settings);
        Self {
            strikes: Strikes::new(LEVEL, sample_rate, &settings),
            sample: sampled.map(|sampled| sampled.sample.clone()),
        }
    }

    /// Changes to other settings. Returns whether the sample is another one, or
    /// there is one where there was none, or the other way round. What was
    /// playing then fades out.
    pub fn set(&mut self, sampled: Option<&Sampled>) -> bool {
        let same = match (&self.sample, sampled) {
            (None, None) => true,
            (Some(old), Some(new)) => Arc::ptr_eq(old, &new.sample),
            _ => false,
        };
        if !same {
            self.strikes.cut_off();
            self.sample = sampled.map(|sampled| sampled.sample.clone());
        }
        if let Some(sampled) = sampled {
            self.strikes.set_knobs(&sampled.settings);
        }
        !same
    }

    /// Strikes the sample. Returns whether there is one.
    pub fn strike(&mut self, gain: f64) -> bool {
        let Some(sample) = &self.sample else {
            return false;
        };
        let sound = Playing {
            sample: sample.clone(),
            position: 0.0,
            speed: 1.0,
            loudness: Decay::new(1.0, f64::INFINITY, 1.0),
        };
        self.strikes.strike(sound, gain);
        true
    }

    pub fn cut_off(&mut self) {
        self.strikes.cut_off();
    }

    pub fn is_ringing(&self) -> bool {
        self.strikes.is_ringing()
    }

    pub fn next_sample(&mut self) -> f64 {
        self.strikes.next_sample()
    }
}

struct Playing {
    sample: Arc<Sample>,
    /// In frames of the sample.
    position: f64,
    /// How far to go for each frame of output.
    speed: f64,
    loudness: Decay,
}

impl Sound for Playing {
    fn set_knobs(&mut self, knobs: &VoiceSettings, sample_rate: f64) {
        self.speed = f64::from(sample::RATE) / sample_rate * knobs.tuning();
        // From a tick to endless, where all of the sample is heard.
        let decay = knobs.get(Knob::Decay) / 100.0;
        let seconds = 0.005 + 0.3 * decay * decay / (1.0 - decay);
        self.loudness.set_seconds(seconds, sample_rate);
    }

    fn next_sample(&mut self) -> f64 {
        let sound = self.sample.at(self.position, self.speed);
        self.position += self.speed;
        sound * self.loudness.next()
    }

    fn is_over(&self) -> bool {
        self.position >= self.sample.frames() as f64 || self.loudness.is_silent()
    }
}
