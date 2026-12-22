//! What a pattern holds: steps and track lengths, but no sound settings, tempo
//! or swing.

use serde::{Deserialize, Serialize};

use crate::{DEFAULT_VELOCITY, STEPS, TRACKS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub on: bool,
    /// From 1 to 127. This and the rest are kept while the step is off, for
    /// when it is turned on again. Recording onto it starts afresh.
    pub velocity: u8,
    /// How often the step plays when it comes up, from 0 to 100 percent.
    #[serde(default = "always")]
    pub probability: u8,
    /// How many hits the step holds, from 1 to 4, evenly spaced.
    #[serde(default = "one_hit")]
    pub ratchet: u8,
}

impl Step {
    pub(crate) const NEW: Self = Self {
        on: false,
        velocity: DEFAULT_VELOCITY,
        probability: 100,
        ratchet: 1,
    };
}

/// For files saved before steps had a probability.
fn always() -> u8 {
    Step::NEW.probability
}

/// For files saved before steps had a ratchet.
fn one_hit() -> u8 {
    Step::NEW.ratchet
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
            steps: [Step::NEW; STEPS],
            length: STEPS,
        }; TRACKS],
    };
}
