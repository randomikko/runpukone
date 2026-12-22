//! The effects settings, as plain data.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// The settings of the effects that all tracks share. Those missing from a
/// project file get their defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    /// Distortion of the whole beat, within [`DRIVE_RANGE`].
    pub drive: f64,
}

/// At 0 the beat is clean. It then gets steadily dirtier, but not much louder.
pub const DRIVE_RANGE: RangeInclusive<f64> = 0.0..=100.0;
