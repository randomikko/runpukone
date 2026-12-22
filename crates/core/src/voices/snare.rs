use super::Sound;
use super::dsp::{Decay, Filter, Noise, Sine};

/// Two tones for the drum head and filtered noise for the wires under it.
#[derive(Clone, Copy)]
pub(crate) struct Snare {
    low: Sine,
    high: Sine,
    head: Decay,
    /// How far above its resting pitch the head starts, as a ratio.
    bend: Decay,
    noise: Noise,
    wires: Decay,
    rumble_cut: Filter,
    hiss_cut: Filter,
}

impl Sound for Snare {
    fn new(sample_rate: f64, noise: Noise) -> Self {
        Self {
            low: Sine::new(sample_rate),
            high: Sine::new(sample_rate),
            head: Decay::new(0.6, 0.045, sample_rate),
            bend: Decay::new(0.6, 0.008, sample_rate),
            noise,
            wires: Decay::new(0.6, 0.065, sample_rate),
            rumble_cut: Filter::new(1200.0, 0.7, sample_rate),
            hiss_cut: Filter::new(9000.0, 0.7, sample_rate),
        }
    }

    fn next_sample(&mut self) -> f64 {
        let bend = 1.0 + self.bend.next();
        let tones = 0.65 * self.low.next(185.0 * bend) + 0.35 * self.high.next(330.0 * bend);
        let hiss = self.hiss_cut.next(self.noise.next()).low;
        let rattle = self.rumble_cut.next(hiss).high;
        tones * self.head.next() + rattle * self.wires.next()
    }

    fn is_over(&self) -> bool {
        self.head.is_silent() && self.wires.is_silent()
    }
}
