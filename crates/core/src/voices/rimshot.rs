use super::dsp::{Decay, Filter, Noise, Sine};
use super::{Sound, Synth};
use crate::kit::{Knob, VoiceSettings};

/// Two short, overdriven tones: the stick on the rim and the shell under it.
#[derive(Clone, Copy)]
pub(crate) struct Rimshot {
    shell: Sine,
    stick: Sine,
    loudness: Decay,
    tuning: f64,
    /// Above 1 there is more stick, and below 1 more shell.
    tone: f64,
    rumble_cut: Filter,
}

impl Rimshot {
    const RING: f64 = 0.009;
}

impl Synth for Rimshot {
    fn new(sample_rate: f64, _noise: Noise) -> Self {
        Self {
            shell: Sine::new(sample_rate),
            stick: Sine::new(sample_rate),
            loudness: Decay::new(1.0, Self::RING, sample_rate),
            tuning: 1.0,
            tone: 1.0,
            rumble_cut: Filter::new(400.0, 0.7, sample_rate),
        }
    }
}

impl Sound for Rimshot {
    fn set_knobs(&mut self, knobs: &VoiceSettings, sample_rate: f64) {
        self.loudness
            .set_seconds(Self::RING * knobs.stretch(), sample_rate);
        self.tuning = knobs.tuning();
        self.tone = knobs.ratio(Knob::Tone);
    }

    fn next_sample(&mut self) -> f64 {
        let shell = self.shell.next(480.0 * self.tuning);
        let stick = self.stick.next(1700.0 * self.tuning);
        let tones = 0.7 * shell / self.tone + stick * self.tone;
        let driven = (2.0 * tones).tanh();
        self.rumble_cut.next(driven).high * self.loudness.next()
    }

    fn is_over(&self) -> bool {
        self.loudness.is_silent()
    }
}
