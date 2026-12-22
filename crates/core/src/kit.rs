//! The kit: the sound settings of all 8 voices, as plain data.

use std::ops::RangeInclusive;

use crate::{CLOSED_HAT, OPEN_HAT, TRACKS};

/// A setting that shapes a voice. Which ones a track has is up to its voice:
/// see [`Knob::of`]. Unless noted, a knob goes from 0 to 100, and 50 is how the
/// voice was designed to sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    /// 50 is the voice's normal level, and 100 twice that.
    Level,
    /// From -100, only on the left, to 100, only on the right.
    Pan,
    /// Semitones up or down.
    Tune,
    Decay,
    /// The beater's click in a kick.
    Click,
    /// Distortion of a kick. Normally at 0, which is none.
    Drive,
    /// The rattle of a snare's wires.
    Snappiness,
    /// From dark to bright.
    Tone,
    /// The time between the hands of a clap.
    Spread,
    /// How far a tom falls in pitch.
    Sweep,
}

pub(crate) const KNOBS: usize = Knob::Sweep as usize + 1;

impl Knob {
    /// The knobs of a track's voice.
    pub fn of(track: usize) -> &'static [Knob] {
        use Knob::*;
        match track {
            0 => &[Level, Pan, Tune, Decay, Click, Drive],
            1 => &[Level, Pan, Tune, Decay, Snappiness, Tone],
            2 => &[Level, Pan, Tune, Decay, Spread],
            CLOSED_HAT | OPEN_HAT => &[Level, Pan, Tune, Decay, Tone],
            5 => &[Level, Pan, Tune, Decay, Sweep],
            6 | 7 => &[Level, Pan, Tune, Decay, Tone],
            _ => panic!("no track {track}"),
        }
    }

    /// Project files use the same names in lower case, so changing one changes
    /// the format.
    pub fn name(self) -> &'static str {
        match self {
            Knob::Level => "Level",
            Knob::Pan => "Pan",
            Knob::Tune => "Tune",
            Knob::Decay => "Decay",
            Knob::Click => "Click",
            Knob::Drive => "Drive",
            Knob::Snappiness => "Snappiness",
            Knob::Tone => "Tone",
            Knob::Spread => "Spread",
            Knob::Sweep => "Sweep",
        }
    }

    pub fn range(self) -> RangeInclusive<f64> {
        match self {
            Knob::Pan => -100.0..=100.0,
            Knob::Tune => -12.0..=12.0,
            _ => 0.0..=100.0,
        }
    }

    pub fn default(self) -> f64 {
        match self {
            Knob::Pan | Knob::Tune | Knob::Drive => 0.0,
            _ => 50.0,
        }
    }
}

/// The settings of one voice, by [`Knob`]. Those that the voice doesn't have
/// stay at 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VoiceSettings(pub [f64; KNOBS]);

impl VoiceSettings {
    pub fn get(&self, knob: Knob) -> f64 {
        self.0[knob as usize]
    }

    /// 0 with the knob at the bottom, 1 in the middle and 2 at the top.
    pub fn amount(&self, knob: Knob) -> f64 {
        self.get(knob) / 50.0
    }

    /// 1/2 with the knob at the bottom, 1 in the middle and 2 at the top.
    pub fn ratio(&self, knob: Knob) -> f64 {
        (self.get(knob) / 50.0 - 1.0).exp2()
    }

    /// What to multiply the voice's pitch by.
    pub fn tuning(&self) -> f64 {
        (self.get(Knob::Tune) / 12.0).exp2()
    }

    /// What to multiply the length of the voice by: 1/4 to 4.
    pub fn stretch(&self) -> f64 {
        self.ratio(Knob::Decay).powi(2)
    }
}

/// The sound settings of all 8 voices. A project has exactly one kit, shared
/// by all its patterns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kit([VoiceSettings; TRACKS]);

impl Default for Kit {
    fn default() -> Self {
        let mut kit = Self([VoiceSettings([0.0; KNOBS]); TRACKS]);
        for track in 0..TRACKS {
            for &knob in Knob::of(track) {
                kit.set(track, knob, knob.default());
            }
        }
        kit
    }
}

impl Kit {
    pub fn get(&self, track: usize, knob: Knob) -> f64 {
        self.0[track].get(knob)
    }

    /// Keeps `value` within the knob's range.
    pub(crate) fn set(&mut self, track: usize, knob: Knob, value: f64) {
        let range = knob.range();
        self.0[track].0[knob as usize] = value.clamp(*range.start(), *range.end());
    }

    pub(crate) fn voice(&self, track: usize) -> &VoiceSettings {
        &self.0[track]
    }
}
