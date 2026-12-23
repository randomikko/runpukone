use super::dsp::{Decay, Filter, Noise, Sine};
use super::{Sound, Synth};
use crate::kit::{Knob, VoiceSettings};

/// Two tones for the drum head and filtered noise for the wires under it.
#[derive(Clone, Copy)]
pub(crate) struct Snare {
    low: Sine,
    high: Sine,
    head: Decay,
    /// How far above its resting pitch the head starts, as a ratio.
    bend: Decay,
    tuning: f64,
    noise: Noise,
    wires: Decay,
    /// What to multiply the wires' loudness by.
    snappiness: f64,
    rumble_cut: Filter,
    hiss_cut: Filter,
}

impl Snare {
    const HEAD_RING: f64 = 0.045;
    const WIRE_RING: f64 = 0.065;
    const RUMBLE_HZ: f64 = 1200.0;
    const HISS_HZ: f64 = 9000.0;
}

impl Synth for Snare {
    fn new(sample_rate: f64, noise: Noise) -> Self {
        Self {
            low: Sine::new(sample_rate),
            high: Sine::new(sample_rate),
            head: Decay::new(0.6, Self::HEAD_RING, sample_rate),
            bend: Decay::new(0.6, 0.008, sample_rate),
            tuning: 1.0,
            noise,
            wires: Decay::new(0.6, Self::WIRE_RING, sample_rate),
            snappiness: 1.0,
            rumble_cut: Filter::new(Self::RUMBLE_HZ, 0.7, sample_rate),
            hiss_cut: Filter::new(Self::HISS_HZ, 0.7, sample_rate),
        }
    }
}

impl Sound for Snare {
    fn set_knobs(&mut self, knobs: &VoiceSettings, sample_rate: f64) {
        self.head
            .set_seconds(Self::HEAD_RING * knobs.stretch(), sample_rate);
        self.wires
            .set_seconds(Self::WIRE_RING * knobs.stretch(), sample_rate);
        self.tuning = knobs.tuning();
        self.snappiness = knobs.amount(Knob::Snappiness);
        let tone = knobs.ratio(Knob::Tone);
        self.rumble_cut
            .set_cutoff(Self::RUMBLE_HZ * tone, sample_rate);
        self.hiss_cut.set_cutoff(Self::HISS_HZ * tone, sample_rate);
    }

    fn next_sample(&mut self) -> f64 {
        let bend = (1.0 + self.bend.next()) * self.tuning;
        let tones = 0.65 * self.low.next(185.0 * bend) + 0.35 * self.high.next(330.0 * bend);
        let hiss = self.hiss_cut.next(self.noise.next()).low;
        let rattle = self.rumble_cut.next(hiss).high;
        tones * self.head.next() + rattle * self.wires.next() * self.snappiness
    }

    fn is_over(&self) -> bool {
        self.head.is_silent() && self.wires.is_silent()
    }
}
