//! The project: everything the user can edit, as plain data.

use crate::effects::Effects;
use crate::kit::Kit;
use crate::mixer::Silencing;
use crate::pattern::Pattern;
use crate::{DEFAULT_SWING, DEFAULT_TEMPO};

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    /// Beats per minute.
    pub tempo: f64,
    /// In percent.
    pub swing: f64,
    pub pattern: Pattern,
    pub kit: Kit,
    pub silencing: Silencing,
    pub effects: Effects,
}

/// The empty project.
impl Default for Project {
    fn default() -> Self {
        Self {
            tempo: DEFAULT_TEMPO,
            swing: DEFAULT_SWING,
            pattern: Pattern::EMPTY,
            kit: Kit::default(),
            silencing: Silencing::default(),
            effects: Effects::default(),
        }
    }
}
