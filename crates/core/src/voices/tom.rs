use super::Sound;
use super::dsp::{Decay, Filter, Noise, Sine};

/// A sine that falls gently in pitch, with a touch of noise for the stick.
#[derive(Clone, Copy)]
pub(crate) struct Tom {
    body: Sine,
    loudness: Decay,
    /// Hertz on top of the body pitch.
    sweep: Decay,
    noise: Noise,
    stick: Decay,
    hiss_cut: Filter,
}

impl Tom {
    const BODY_HZ: f64 = 115.0;
}

impl Sound for Tom {
    fn new(sample_rate: f64, noise: Noise) -> Self {
        Self {
            body: Sine::new(sample_rate),
            loudness: Decay::new(0.9, 0.13, sample_rate),
            sweep: Decay::new(90.0, 0.045, sample_rate),
            noise,
            stick: Decay::new(0.4, 0.006, sample_rate),
            hiss_cut: Filter::new(2500.0, 0.7, sample_rate),
        }
    }

    fn next_sample(&mut self) -> f64 {
        let body = self.body.next(Self::BODY_HZ + self.sweep.next());
        let stick = self.hiss_cut.next(self.noise.next()).low;
        body * self.loudness.next() + stick * self.stick.next()
    }

    fn is_over(&self) -> bool {
        self.loudness.is_silent()
    }
}
