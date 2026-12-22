//! Turns a project into a file and back.
//!
//! The file is JSON. The pattern, silencing and effects types are stored as they
//! are, so renaming a field in them changes the format.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display};
use std::fs;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::effects::{DRIVE_RANGE, EFFECT_RANGE, Effects, FEEDBACK_RANGE};
use crate::kit::{Kit, Knob};
use crate::mixer::Silencing;
use crate::pattern::Pattern;
use crate::project::Project;
use crate::{
    PATTERNS, PROBABILITY_RANGE, RATCHET_RANGE, STEPS, SWING_RANGE, TEMPO_RANGE, TRACKS,
    VELOCITY_RANGE,
};

const VERSION: u64 = 1;

#[derive(Serialize, Deserialize)]
struct File {
    version: u64,
    tempo: f64,
    swing: f64,
    /// The knobs of each track's voice, by name.
    kit: [BTreeMap<String, f64>; TRACKS],
    silencing: Silencing,
    #[serde(default)]
    effects: Effects,
    /// Files saved before there were 16 patterns hold fewer. The rest are empty.
    patterns: Vec<Pattern>,
}

#[derive(Deserialize)]
struct Header {
    version: u64,
}

/// Why a project file can't be opened.
#[derive(Debug)]
pub enum OpenError {
    Unreadable(io::Error),
    Damaged(String),
    /// The file was saved by a newer version of Runpukone.
    Newer,
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Unreadable(error) => write!(f, "The file can't be read: {error}."),
            Self::Damaged(problem) => write!(
                f,
                "The file is damaged or isn't a Runpukone project.\nDetails: {problem}."
            ),
            Self::Newer => write!(
                f,
                "The file was saved by a newer version of Runpukone. Update Runpukone to open it."
            ),
        }
    }
}

impl Error for OpenError {}

impl From<serde_json::Error> for OpenError {
    fn from(error: serde_json::Error) -> Self {
        Self::Damaged(error.to_string())
    }
}

impl Project {
    /// The contents of a project file.
    pub(crate) fn to_json(&self) -> Vec<u8> {
        let file = File {
            version: VERSION,
            tempo: self.tempo,
            swing: self.swing,
            kit: std::array::from_fn(|track| {
                let knobs = Knob::of(track).iter();
                knobs
                    .map(|&knob| (name(knob).into(), self.kit.get(track, knob)))
                    .collect()
            }),
            silencing: self.silencing,
            effects: self.effects,
            patterns: self.patterns.to_vec(),
        };
        serde_json::to_vec_pretty(&file).expect("a project is always valid JSON")
    }

    /// Checks everything, so that whatever comes out is safe to play.
    pub(crate) fn from_json(json: &[u8]) -> Result<Self, OpenError> {
        // The version comes first, because anything else may have changed in a
        // newer one.
        let Header { version } = serde_json::from_slice(json)?;
        if version > VERSION {
            return Err(OpenError::Newer);
        }
        if version == 0 {
            return Err(OpenError::Damaged("there is no version 0".into()));
        }
        let file: File = serde_json::from_slice(json)?;
        check("tempo", file.tempo, TEMPO_RANGE)?;
        check("swing", file.swing, SWING_RANGE)?;
        check("number of patterns", file.patterns.len(), 1..=PATTERNS)?;
        for track in file.patterns.iter().flat_map(|pattern| &pattern.tracks) {
            check("track length", track.length, 1..=STEPS)?;
            for step in &track.steps {
                check("velocity", step.velocity, VELOCITY_RANGE)?;
                check("probability", step.probability, PROBABILITY_RANGE)?;
                check("ratchet", step.ratchet, RATCHET_RANGE)?;
            }
        }
        let Effects {
            sends,
            reverb,
            delay,
            drive,
        } = &file.effects;
        for sends in sends {
            check("reverb send", sends.reverb, EFFECT_RANGE)?;
            check("delay send", sends.delay, EFFECT_RANGE)?;
        }
        check("reverb decay", reverb.decay, EFFECT_RANGE)?;
        check("reverb tone", reverb.tone, EFFECT_RANGE)?;
        check("delay feedback", delay.feedback, FEEDBACK_RANGE)?;
        check("delay tone", delay.tone, EFFECT_RANGE)?;
        check("master drive", *drive, DRIVE_RANGE)?;
        let mut kit = Kit::default();
        for (track, knobs) in file.kit.iter().enumerate() {
            for (knob_name, &value) in knobs {
                let mut knobs = Knob::of(track).iter();
                let Some(&knob) = knobs.find(|&&knob| name(knob) == knob_name) else {
                    let problem = format!("track {} has no knob {knob_name:?}", track + 1);
                    return Err(OpenError::Damaged(problem));
                };
                check(knob_name, value, knob.range())?;
                kit.set(track, knob, value);
            }
        }
        let mut patterns = [Pattern::EMPTY; PATTERNS];
        patterns[..file.patterns.len()].copy_from_slice(&file.patterns);
        Ok(Self {
            tempo: file.tempo,
            swing: file.swing,
            patterns,
            kit,
            silencing: file.silencing,
            effects: file.effects,
        })
    }

    /// If this fails, a file that was there before is still there as it was.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        replace(path, &self.to_json())
    }

    pub fn read(path: &Path) -> Result<Self, OpenError> {
        Self::from_json(&fs::read(path).map_err(OpenError::Unreadable)?)
    }
}

/// Writes a new file beside the old one and then puts it in its place, so
/// that the old one survives if anything goes wrong.
pub(crate) fn replace(path: &Path, contents: &[u8]) -> io::Result<()> {
    // Replaces the file that a link points to, not the link.
    let path = &fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let old_permissions = fs::metadata(path).map(|old| old.permissions()).ok();
    if old_permissions.as_ref().is_some_and(|old| old.readonly()) {
        let denied = io::ErrorKind::PermissionDenied;
        return Err(io::Error::new(denied, "the file is locked"));
    }
    let folder = path.parent().filter(|path| !path.as_os_str().is_empty());
    let mut file = tempfile::Builder::new()
        .prefix(".runpukone-")
        .permissions(fs::Permissions::from_mode(0o666))
        .tempfile_in(folder.unwrap_or(Path::new(".")))?;
    file.write_all(contents)?;
    if let Some(permissions) = old_permissions {
        file.as_file().set_permissions(permissions)?;
    }
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// NaN is outside every range.
fn check<T: PartialOrd + Display>(
    what: &str,
    value: T,
    range: RangeInclusive<T>,
) -> Result<(), OpenError> {
    if range.contains(&value) {
        return Ok(());
    }
    let (low, high) = range.into_inner();
    Err(OpenError::Damaged(format!(
        "the {what} is {value}, but should be from {low} to {high}"
    )))
}

/// What a knob is called in the file.
fn name(knob: Knob) -> &'static str {
    match knob {
        Knob::Level => "level",
        Knob::Pan => "pan",
        Knob::Tune => "tune",
        Knob::Decay => "decay",
        Knob::Click => "click",
        Knob::Drive => "drive",
        Knob::Snappiness => "snappiness",
        Knob::Tone => "tone",
        Knob::Spread => "spread",
        Knob::Sweep => "sweep",
    }
}
