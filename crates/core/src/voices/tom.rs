use super::dsp::{Decay, Filter, Noise, Sine};
use super::{Sound, Synth};
use crate::kit::{Knob, VoiceSettings};

/// A sine that falls gently in pitch, with a touch of noise for the stick.
#[derive(Clone, Copy)]
pub(crate) struct Tom {
    body: Sine,
    loudness: Decay,
    tuning: f64,
    /// Hertz on top of the body pitch.
    sweep: Decay,
    /// What to multiply the sweep by.
    sweep_amount: f64,
    noise: Noise,
    stick: Decay,
    hiss_cut: Filter,
}

impl Tom {
    const BODY_HZ: f64 = 115.0;
    const RING: f64 = 0.13;
}

impl Synth for Tom {
    fn new(sample_rate: f64, noise: Noise) -> Self {
        Self {
            body: Sine::new(sample_rate),
            loudness: Decay::new(0.9, Self::RING, sample_rate),
            tuning: 1.0,
            sweep: Decay::new(90.0, 0.045, sample_rate),
            sweep_amount: 1.0,
            noise,
            stick: Decay::new(0.4, 0.006, sample_rate),
            hiss_cut: Filter::new(2500.0, 0.7, sample_rate),
        }
    }
}

impl Sound for Tom {
    fn set_knobs(&mut self, knobs: &VoiceSettings, sample_rate: f64) {
        self.loudness
            .set_seconds(Self::RING * knobs.stretch(), sample_rate);
        self.tuning = knobs.tuning();
        self.sweep_amount = knobs.amount(Knob::Sweep);
    }

    fn next_sample(&mut self) -> f64 {
        let sweep = self.sweep.next() * self.sweep_amount;
        let body = self.body.next((Self::BODY_HZ + sweep) * self.tuning);
        let stick = self.hiss_cut.next(self.noise.next()).low;
        body * self.loudness.next() + stick * self.stick.next()
    }

    fn is_over(&self) -> bool {
        self.loudness.is_silent()
    }
}
