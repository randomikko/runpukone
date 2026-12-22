//! The project: everything the user can edit, as plain data.

use crate::kit::Kit;
use crate::mixer::Silencing;
use crate::pattern::Pattern;
use crate::{DEFAULT_SWING, DEFAULT_TEMPO, PATTERNS};

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    /// Beats per minute.
    pub tempo: f64,
    /// In percent.
    pub swing: f64,
    pub patterns: [Pattern; PATTERNS],
    pub kit: Kit,
    pub silencing: Silencing,
}

/// The empty project.
impl Default for Project {
    fn default() -> Self {
        Self {
            tempo: DEFAULT_TEMPO,
            swing: DEFAULT_SWING,
            patterns: [Pattern::EMPTY; PATTERNS],
            kit: Kit::default(),
            silencing: Silencing::default(),
        }
    }
}
