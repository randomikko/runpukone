use super::Sound;
use super::dsp::{Decay, Filter, Noise, Sine};

/// Two short, overdriven tones: the stick on the rim and the shell under it.
#[derive(Clone, Copy)]
pub(crate) struct Rimshot {
    shell: Sine,
    stick: Sine,
    loudness: Decay,
    rumble_cut: Filter,
}

impl Sound for Rimshot {
    fn new(sample_rate: f64, _noise: Noise) -> Self {
        Self {
            shell: Sine::new(sample_rate),
            stick: Sine::new(sample_rate),
            loudness: Decay::new(1.0, 0.009, sample_rate),
            rumble_cut: Filter::new(400.0, 0.7, sample_rate),
        }
    }

    fn next_sample(&mut self) -> f64 {
        let tones = 0.7 * self.shell.next(480.0) + self.stick.next(1700.0);
        let driven = (2.0 * tones).tanh();
        self.rumble_cut.next(driven).high * self.loudness.next()
    }

    fn is_over(&self) -> bool {
        self.loudness.is_silent()
    }
}
