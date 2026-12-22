//! What a pattern holds: steps and track lengths, but no sound settings, tempo
//! or swing.

use serde::{Deserialize, Serialize};

use crate::{DEFAULT_VELOCITY, STEPS, TRACKS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub on: bool,
    /// From 1 to 127. Kept while the step is off, for when it is turned on
    /// again.
    pub velocity: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    /// All 16 steps, including any beyond `length`, which don't play.
    pub steps: [Step; STEPS],
    /// The number of steps, from 1 to 16, that play before the track loops.
    pub length: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pattern {
    pub tracks: [Track; TRACKS],
}

impl Pattern {
    pub(crate) const EMPTY: Self = Self {
        tracks: [Track {
            steps: [Step {
                on: false,
                velocity: DEFAULT_VELOCITY,
            }; STEPS],
            length: STEPS,
        }; TRACKS],
    };
}
