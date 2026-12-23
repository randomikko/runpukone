use super::dsp::{Decay, Noise, Sine};
use super::{Sound, Synth};
use crate::kit::{Knob, VoiceSettings};

/// A sine that drops quickly in pitch and dies away.
#[derive(Clone, Copy)]
pub(crate) struct Kick {
    body: Sine,
    loudness: Decay,
    tuning: f64,
    /// Hertz on top of the body pitch: a long drop for punch...
    punch: Decay,
    /// ...and a very short one that is heard as the beater's click.
    click: Decay,
    /// What to multiply the click by.
    click_amount: f64,
    /// From 0, clean, to 1, fully distorted.
    drive: f64,
}

impl Kick {
    const BODY_HZ: f64 = 50.0;
    const RING: f64 = 0.15;
}

impl Synth for Kick {
    fn new(sample_rate: f64, _noise: Noise) -> Self {
        Self {
            body: Sine::new(sample_rate),
            loudness: Decay::new(1.0, Self::RING, sample_rate),
            tuning: 1.0,
            punch: Decay::new(110.0, 0.030, sample_rate),
            click: Decay::new(1200.0, 0.0015, sample_rate),
            click_amount: 1.0,
            drive: 0.0,
        }
    }
}

impl Sound for Kick {
    fn set_knobs(&mut self, knobs: &VoiceSettings, sample_rate: f64) {
        self.loudness
            .set_seconds(Self::RING * knobs.stretch(), sample_rate);
        self.tuning = knobs.tuning();
        self.click_amount = knobs.amount(Knob::Click);
        self.drive = knobs.get(Knob::Drive) / 100.0;
    }

    fn next_sample(&mut self) -> f64 {
        let body = (Self::BODY_HZ + self.punch.next()) * self.tuning;
        let click = self.click.next() * self.click_amount;
        let clean = self.body.next(body + click) * self.loudness.next();
        // Louder into the distortion as the drive goes up, and evened out after
        // it so that a full wave keeps its height.
        let gain = 1.0 + 7.0 * self.drive;
        let distorted = (gain * clean).tanh() / gain.tanh();
        clean + self.drive * (distorted - clean)
    }

    fn is_over(&self) -> bool {
        self.loudness.is_silent()
    }
}
