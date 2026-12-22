//! The effects settings, as plain data.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::TRACKS;

/// The range of every send, and of the reverb's and the delay's settings except
/// for the feedback.
pub const EFFECT_RANGE: RangeInclusive<f64> = 0.0..=100.0;
/// In percent. It stops short of 100 so that echoes always die away.
pub const FEEDBACK_RANGE: RangeInclusive<f64> = 0.0..=90.0;

/// At 0 the beat is clean. It then gets steadily dirtier, but not much louder.
pub const DRIVE_RANGE: RangeInclusive<f64> = 0.0..=100.0;

/// The effects settings of a project. In a file, any that are missing get
/// their defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub sends: [Sends; TRACKS],
    pub reverb: Reverb,
    pub delay: Delay,
    /// Distortion of the whole beat, within [`DRIVE_RANGE`].
    pub drive: f64,
}

/// How much of a track goes to each shared effect. Normally none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sends {
    pub reverb: f64,
    pub delay: f64,
}

impl Sends {
    /// Keeps every setting within its range. `None` if one isn't a number.
    pub(crate) fn within_range(self) -> Option<Self> {
        Some(Self {
            reverb: within(EFFECT_RANGE, self.reverb)?,
            delay: within(EFFECT_RANGE, self.delay)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reverb {
    /// From a small room to a huge hall.
    pub decay: f64,
    /// From dark to bright.
    pub tone: f64,
}

impl Default for Reverb {
    fn default() -> Self {
        Self {
            decay: 50.0,
            tone: 50.0,
        }
    }
}

impl Reverb {
    /// Like [`Sends::within_range`].
    pub(crate) fn within_range(self) -> Option<Self> {
        Some(Self {
            decay: within(EFFECT_RANGE, self.decay)?,
            tone: within(EFFECT_RANGE, self.tone)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Delay {
    /// The time from one echo to the next.
    pub time: NoteLength,
    /// How loud each echo is compared to the one before it, in percent.
    pub feedback: f64,
    /// From dark to bright. Every echo is a little darker than the last.
    pub tone: f64,
}

impl Default for Delay {
    fn default() -> Self {
        Self {
            time: NoteLength::DottedEighth,
            feedback: 40.0,
            tone: 50.0,
        }
    }
}

impl Delay {
    /// Like [`Sends::within_range`].
    pub(crate) fn within_range(self) -> Option<Self> {
        Some(Self {
            time: self.time,
            feedback: within(FEEDBACK_RANGE, self.feedback)?,
            tone: within(EFFECT_RANGE, self.tone)?,
        })
    }
}

fn within(range: RangeInclusive<f64>, value: f64) -> Option<f64> {
    let (low, high) = range.into_inner();
    value.is_finite().then(|| value.clamp(low, high))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteLength {
    Sixteenth,
    EighthTriplet,
    Eighth,
    QuarterTriplet,
    DottedEighth,
    Quarter,
    DottedQuarter,
    Half,
}

impl NoteLength {
    /// From the shortest to the longest.
    pub const ALL: [Self; 8] = [
        Self::Sixteenth,
        Self::EighthTriplet,
        Self::Eighth,
        Self::QuarterTriplet,
        Self::DottedEighth,
        Self::Quarter,
        Self::DottedQuarter,
        Self::Half,
    ];

    /// In quarter notes.
    pub(crate) fn beats(self) -> f64 {
        match self {
            Self::Sixteenth => 1.0 / 4.0,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Eighth => 1.0 / 2.0,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::DottedEighth => 3.0 / 4.0,
            Self::Quarter => 1.0,
            Self::DottedQuarter => 3.0 / 2.0,
            Self::Half => 2.0,
        }
    }
}
