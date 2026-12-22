use super::Sound;
use super::dsp::{Decay, Noise, Sine};

/// A sine that drops quickly in pitch and dies away.
#[derive(Clone, Copy)]
pub(crate) struct Kick {
    body: Sine,
    loudness: Decay,
    /// Hertz on top of the body pitch: a long drop for punch...
    punch: Decay,
    /// ...and a very short one that is heard as the beater's click.
    click: Decay,
}

impl Kick {
    const BODY_HZ: f64 = 50.0;
}

impl Sound for Kick {
    fn new(sample_rate: f64, _noise: Noise) -> Self {
        Self {
            body: Sine::new(sample_rate),
            loudness: Decay::new(1.0, 0.15, sample_rate),
            punch: Decay::new(110.0, 0.030, sample_rate),
            click: Decay::new(1200.0, 0.0015, sample_rate),
        }
    }

    fn next_sample(&mut self) -> f64 {
        let pitch = Self::BODY_HZ + self.punch.next() + self.click.next();
        self.body.next(pitch) * self.loudness.next()
    }

    fn is_over(&self) -> bool {
        self.loudness.is_silent()
    }
}
