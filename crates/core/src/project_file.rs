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
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};

use crate::effects::{DRIVE_RANGE, EFFECT_RANGE, Effects, FEEDBACK_RANGE};
use crate::kit::{Kit, Knob, Sampled, VoiceSettings};
use crate::mixer::Silencing;
use crate::pattern::Pattern;
use crate::project::Project;
use crate::sample::Sample;
use crate::{
    PATTERNS, PROBABILITY_RANGE, RATCHET_RANGE, STEPS, SWING_RANGE, TEMPO_RANGE, TRACKS,
    VELOCITY_RANGE,
};

/// The first version that has samples.
const VERSION: u64 = 2;
/// What a project without samples is saved as, so that Runpukone 0.1 opens it.
const VERSION_WITHOUT_SAMPLES: u64 = 1;

#[derive(Serialize, Deserialize)]
struct File {
    version: u64,
    tempo: f64,
    swing: f64,
    /// The knobs of each track's synthesized voice, by name.
    kit: [Knobs; TRACKS],
    /// What tracks play in place of that.
    #[serde(default, skip_serializing_if = "are_none")]
    samples: [Option<StoredSample>; TRACKS],
    silencing: Silencing,
    #[serde(default)]
    effects: Effects,
    /// Files saved before there were 16 patterns hold fewer. The rest are empty.
    patterns: Vec<Pattern>,
}

type Knobs = BTreeMap<String, f64>;

#[derive(Serialize, Deserialize)]
struct StoredSample {
    name: String,
    knobs: Knobs,
    /// Mono at 48 kHz, in whole numbers of 24 bits, as Base64.
    audio: String,
}

fn are_none(samples: &[Option<StoredSample>; TRACKS]) -> bool {
    samples.iter().all(Option::is_none)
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
        let samples = std::array::from_fn(|track| {
            let sampled = self.kit.sound(track).sampled()?;
            Some(StoredSample {
                name: sampled.sample.name().into(),
                knobs: knobs_to_store(Knob::OF_SAMPLE, &sampled.settings),
                audio: BASE64_STANDARD.encode(sampled.sample.to_bytes()),
            })
        });
        let file = File {
            version: match are_none(&samples) {
                true => VERSION_WITHOUT_SAMPLES,
                false => VERSION,
            },
            tempo: self.tempo,
            swing: self.swing,
            kit: std::array::from_fn(|track| {
                knobs_to_store(Knob::of(track), self.kit.synth(track))
            }),
            samples,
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
            for (knob, value) in stored_knobs(track, Knob::of(track), knobs)? {
                kit.set(track, knob, value);
            }
        }
        // Afterwards, because from then on the knobs are those of the sample.
        for (track, stored) in file.samples.into_iter().enumerate() {
            let Some(stored) = stored else { continue };
            let damaged = |problem| OpenError::Damaged(format!("track {}: {problem}", track + 1));
            let bytes = BASE64_STANDARD.decode(&stored.audio);
            let bytes = bytes.map_err(|error| damaged(error.to_string()))?;
            let sample = Sample::from_bytes(stored.name, &bytes).map_err(damaged)?;
            let mut sampled = Sampled::new(Arc::new(sample));
            for (knob, value) in stored_knobs(track, Knob::OF_SAMPLE, &stored.knobs)? {
                sampled.settings.set(knob, value);
            }
            kit.set_sampled(track, Some(sampled));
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
    let mut file = tempfile::Builder::new();
    file.prefix(".runpukone-");
    // Elsewhere the folder decides who may use the file.
    #[cfg(unix)]
    file.permissions(fs::Permissions::from_mode(0o666));
    let mut file = file
        .tempfile_in(folder.unwrap_or(Path::new(".")))
        .map_err(without_path)?;
    file.write_all(contents)?;
    if let Some(permissions) = old_permissions {
        file.as_file().set_permissions(permissions)?;
    }
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// Leaves out the name of the temporary file, which means nothing to the user
/// and is another one at each try.
fn without_path(error: io::Error) -> io::Error {
    let text = error.to_string();
    // `tempfile` adds this, and doesn't give out the error it was added to.
    match text.split_once(" at path ") {
        Some((reason, _)) => io::Error::new(error.kind(), reason),
        None => error,
    }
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

fn knobs_to_store(knobs: &[Knob], settings: &VoiceSettings) -> Knobs {
    let knobs = knobs.iter();
    knobs
        .map(|&knob| (name(knob), settings.get(knob)))
        .collect()
}

/// Which of `knobs` are in the file, and where they are.
fn stored_knobs(
    track: usize,
    knobs: &[Knob],
    stored: &Knobs,
) -> Result<Vec<(Knob, f64)>, OpenError> {
    let known = |(knob_name, &value): (&String, &f64)| {
        let Some(&knob) = knobs.iter().find(|&&knob| name(knob) == *knob_name) else {
            let problem = format!("track {} has no knob {knob_name:?}", track + 1);
            return Err(OpenError::Damaged(problem));
        };
        check(knob_name, value, knob.range())?;
        Ok((knob, value))
    };
    stored.iter().map(known).collect()
}

/// What a knob is called in the file.
fn name(knob: Knob) -> String {
    knob.name().to_lowercase()
}
