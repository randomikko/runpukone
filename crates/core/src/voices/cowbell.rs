use super::Sound;
use super::dsp::{Decay, Filter, Noise, Square};

/// Two clashing square waves with a hard edge and a longer ring.
#[derive(Clone, Copy)]
pub(crate) struct Cowbell {
    notes: [Square; 2],
    body: Filter,
    edge: Decay,
    ring: Decay,
}

impl Sound for Cowbell {
    fn new(sample_rate: f64, _noise: Noise) -> Self {
        Self {
            notes: [540.0, 800.0].map(|hz| Square::new(hz, 0.0, sample_rate)),
            body: Filter::new(1000.0, 1.0, sample_rate),
            edge: Decay::new(0.5, 0.012, sample_rate),
            ring: Decay::new(0.4, 0.11, sample_rate),
        }
    }

    fn next_sample(&mut self) -> f64 {
        let notes = self.notes.iter_mut().map(Square::next).sum();
        self.body.next(notes).band * (self.edge.next() + self.ring.next())
    }

    fn is_over(&self) -> bool {
        self.edge.is_silent() && self.ring.is_silent()
    }
}
