use super::dsp::{Decay, Filter, Noise, Square};
use super::{Sound, Synth};
use crate::kit::{Knob, VoiceSettings};

/// Two clashing square waves with a hard edge and a longer ring.
#[derive(Clone, Copy)]
pub(crate) struct Cowbell {
    notes: [Square; 2],
    body: Filter,
    edge: Decay,
    ring: Decay,
}

impl Cowbell {
    const NOTES_HZ: [f64; 2] = [540.0, 800.0];
    const BODY_HZ: f64 = 1000.0;
    const RING: f64 = 0.11;
}

impl Synth for Cowbell {
    fn new(sample_rate: f64, _noise: Noise) -> Self {
        Self {
            notes: Self::NOTES_HZ.map(|hz| Square::new(hz, 0.0, sample_rate)),
            body: Filter::new(Self::BODY_HZ, 1.0, sample_rate),
            edge: Decay::new(0.5, 0.012, sample_rate),
            ring: Decay::new(0.4, Self::RING, sample_rate),
        }
    }
}

impl Sound for Cowbell {
    fn set_knobs(&mut self, knobs: &VoiceSettings, sample_rate: f64) {
        self.ring
            .set_seconds(Self::RING * knobs.stretch(), sample_rate);
        for (note, hz) in self.notes.iter_mut().zip(Self::NOTES_HZ) {
            note.set_hz(hz * knobs.tuning(), sample_rate);
        }
        let body = Self::BODY_HZ * knobs.tuning() * knobs.ratio(Knob::Tone);
        self.body.set_cutoff(body, sample_rate);
    }

    fn next_sample(&mut self) -> f64 {
        let notes = self.notes.iter_mut().map(Square::next).sum();
        self.body.next(notes).band * (self.edge.next() + self.ring.next())
    }

    fn is_over(&self) -> bool {
        self.edge.is_silent() && self.ring.is_silent()
    }
}
