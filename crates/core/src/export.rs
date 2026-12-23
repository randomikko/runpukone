//! Exports a pattern as WAV files.
//!
//! A renderer of its own plays a copy of the project on a thread of its own, so
//! playback and the interface go on as usual. Files are written to a hidden
//! folder beside the place they are meant for, and moved there once all of them
//! are complete. Whatever stops an export, it leaves nothing that looks like one.

use std::error::Error;
use std::fmt;
use std::fs::{self, File};
use std::io;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::project::Project;
use crate::random;
use crate::renderer::Renderer;
use crate::wav::{INT24_LOUDEST, SampleFormat, WavWriter};
use crate::{EXPORT_BARS_RANGE, PATTERNS, STEPS, TRACK_NAMES, TRACKS};

const SAMPLE_RATE: u32 = 48_000;
/// Echoes can go on for minutes. A tail that is still sounding after this many
/// seconds ends there.
const LONGEST_TAIL: u64 = 60;
/// The seconds at the end of the longest tail in which it fades out.
const FADE: u64 = 10;
/// The frames that drive's filters need to settle after the last sound: 10 ms.
const SETTLING: u64 = 480;
/// Frames between two looks at whether to go on.
const CHECK_EVERY: u64 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportSettings {
    /// Counted from 0.
    pub pattern: usize,
    /// Kept within [`EXPORT_BARS_RANGE`].
    pub bars: u32,
    pub files: WhichFiles,
    pub format: SampleFormat,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            pattern: 0,
            bars: 4,
            files: WhichFiles::Mix,
            format: SampleFormat::Int24,
        }
    }
}

impl ExportSettings {
    /// How long the bars last at this tempo, without the tail.
    pub fn length(&self, tempo: f64) -> Duration {
        Duration::from_secs_f64(f64::from(self.bars) * bar_seconds(tempo))
    }

    /// Whether the export fits in a WAV file at this tempo, however long its
    /// tail turns out to be.
    pub fn check_length(&self, tempo: f64) -> Result<(), ExportError> {
        let longest = f64::from(self.format.most_frames()) / f64::from(SAMPLE_RATE);
        let most_bars = ((longest - LONGEST_TAIL as f64) / bar_seconds(tempo)) as u32;
        if self.bars <= most_bars {
            return Ok(());
        }
        Err(ExportError::TooLong {
            tempo,
            format: self.format,
            most_bars,
        })
    }
}

/// A step is a quarter of a beat.
fn bar_seconds(tempo: f64) -> f64 {
    STEPS as f64 / 4.0 * 60.0 / tempo
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhichFiles {
    /// One file with everything, as it is heard.
    Mix,
    /// A folder with a file for each track that has something to play and isn't
    /// silenced. They hold the tracks after level and pan, without reverb,
    /// delay, drive or limiter, and all start and end together.
    Tracks,
}

/// What an export has made.
#[derive(Clone, Debug, PartialEq)]
pub struct Exported {
    /// The file, or the folder with the separate tracks.
    pub path: PathBuf,
    /// How many decibels all tracks were turned down by, so that the loudest
    /// fits in 24 bits. Normally 0.
    pub turned_down: f64,
    /// Whether the tail was so long that it was faded out.
    pub faded_out: bool,
}

/// Why an export has made nothing.
#[derive(Debug)]
pub enum ExportError {
    /// The pattern has nothing to play.
    Silent,
    /// The bars wouldn't fit in a WAV file.
    TooLong {
        tempo: f64,
        format: SampleFormat,
        most_bars: u32,
    },
    Cancelled,
    Unwritable(io::Error),
    /// A bug in Runpukone.
    Crashed,
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Silent => write!(
                f,
                "The pattern has nothing to play. Its steps are off, or their tracks are \
                 silenced by mute or solo."
            ),
            Self::TooLong {
                tempo,
                format,
                most_bars,
            } => {
                let format = match format {
                    SampleFormat::Int24 => "24-bit",
                    SampleFormat::Float32 => "32-bit float",
                };
                write!(
                    f,
                    "Too long for a WAV file, which can't be larger than 4 GB. At {tempo} BPM, \
                     at most {most_bars} bars fit in {format}."
                )
            }
            Self::Cancelled => write!(f, "The export was cancelled."),
            Self::Unwritable(error) => match error.kind() {
                io::ErrorKind::StorageFull => write!(f, "The disk is full."),
                io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                    write!(f, "Runpukone isn't allowed to write to that folder.")
                }
                io::ErrorKind::NotFound => write!(f, "The folder is no longer there."),
                _ => write!(f, "The files can't be written: {error}."),
            },
            Self::Crashed => write!(f, "Something went wrong in Runpukone."),
        }
    }
}

impl Error for ExportError {}

impl From<io::Error> for ExportError {
    fn from(error: io::Error) -> Self {
        Self::Unwritable(error)
    }
}

/// An export under way. Dropping it cancels it, and waits until nothing is left
/// of it.
pub struct Export {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    cancelled: AtomicBool,
    percent: AtomicU32,
    result: Mutex<Option<Result<Exported, ExportError>>>,
}

impl Export {
    /// Exports a pattern into `folder`. The names of the files begin with
    /// `name`, which is what the project is called. Files that are there already
    /// are never replaced: if a name is taken, the new one gets a number.
    ///
    /// `on_change` is called when [`Self::percent`] has changed, and when there
    /// is a result.
    pub fn start(
        project: Project,
        settings: ExportSettings,
        name: &str,
        folder: &Path,
        on_change: impl Fn() + Send + 'static,
    ) -> Self {
        assert!(
            settings.pattern < PATTERNS,
            "no pattern {}",
            settings.pattern
        );
        let (first, last) = EXPORT_BARS_RANGE.into_inner();
        let settings = ExportSettings {
            bars: settings.bars.clamp(first, last),
            ..settings
        };
        let shared = Arc::new(Shared::default());
        let job = Job {
            project,
            settings,
            name: file_name(name),
            folder: folder.to_owned(),
            shared: shared.clone(),
            on_change,
        };
        let thread = thread::spawn(move || {
            let result = catch_unwind(AssertUnwindSafe(|| job.run()));
            let result = result.unwrap_or(Err(ExportError::Crashed));
            *job.shared.result.lock().unwrap() = Some(result);
            (job.on_change)();
        });
        Self {
            shared,
            thread: Some(thread),
        }
    }

    /// How far it is, from 0 to 100.
    pub fn percent(&self) -> u32 {
        self.shared.percent.load(Ordering::Relaxed)
    }

    /// Asks it to stop, without waiting. The result tells whether it did or was
    /// already complete.
    pub fn cancel(&self) {
        self.shared.cancelled.store(true, Ordering::Relaxed);
    }

    /// What came out, once it is over.
    pub fn take_result(&mut self) -> Option<Result<Exported, ExportError>> {
        self.shared.result.lock().unwrap().take()
    }
}

impl Drop for Export {
    fn drop(&mut self) {
        self.cancel();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Job<F> {
    project: Project,
    settings: ExportSettings,
    name: String,
    folder: PathBuf,
    shared: Arc<Shared>,
    on_change: F,
}

impl<F: Fn()> Job<F> {
    fn run(&self) -> Result<Exported, ExportError> {
        let playing: Vec<_> = (0..TRACKS).filter(|&track| self.plays(track)).collect();
        if playing.is_empty() {
            return Err(ExportError::Silent);
        }
        self.settings.check_length(self.project.tempo)?;
        let title = format!("{} pattern {}", self.name, self.settings.pattern + 1);
        // Removed with all that is in it, unless it is moved away.
        let mut unfinished = tempfile::Builder::new();
        unfinished.prefix(".runpukone-unfinished-");
        // Elsewhere the folder around it decides who may use it.
        #[cfg(unix)]
        unfinished.permissions(fs::Permissions::from_mode(0o777));
        let unfinished = unfinished.tempdir_in(&self.folder)?;
        match self.settings.files {
            WhichFiles::Mix => {
                let file = unfinished.path().join("mix.wav");
                let faded_out = self.write_mix(&file)?;
                Ok(Exported {
                    path: self.publish(&file, &title, ".wav")?,
                    turned_down: 0.0,
                    faded_out,
                })
            }
            WhichFiles::Tracks => {
                let (turned_down, faded_out) = self.write_tracks(unfinished.path(), &playing)?;
                let path = self.publish(unfinished.path(), &format!("{title} tracks"), "")?;
                let _ = unfinished.keep();
                Ok(Exported {
                    path,
                    turned_down,
                    faded_out,
                })
            }
        }
    }

    /// Whether a track can be heard and has a step that can play.
    fn plays(&self, track: usize) -> bool {
        let steps = &self.project.patterns[self.settings.pattern].tracks[track];
        let mut steps = steps.steps[..steps.length].iter();
        self.project.silencing.is_audible(track)
            && steps.any(|step| step.on && step.probability > 0)
    }

    /// Returns whether the tail was faded out.
    fn write_mix(&self, path: &Path) -> Result<bool, ExportError> {
        let mut file = WavWriter::create(path, SAMPLE_RATE, self.settings.format)?;
        let mut performance = self.perform(random::new_seed());
        while let Some(tracks) = performance.next_tracks() {
            self.check_in(&performance, 0, 1)?;
            let gain = performance.fade();
            let mix = performance.renderer.mix(&tracks);
            file.write(mix.map(|side| side * gain))?;
        }
        file.finish()?;
        Ok(performance.is_fading())
    }

    /// Returns by how many decibels the tracks were turned down, and whether the
    /// tail was faded out.
    fn write_tracks(&self, folder: &Path, tracks: &[usize]) -> Result<(f64, bool), ExportError> {
        // The same seed gives the same performance each time.
        let seed = random::new_seed();
        // Nothing limits a single track, so it can be too loud for 24 bits. That
        // has to be known before the first sample is written.
        let measured = self.settings.format == SampleFormat::Int24;
        let turned_down = match measured {
            true => decibels_over(self.peak(seed, tracks)?),
            false => 0.0,
        };
        let gain = 10_f64.powf(-turned_down / 20.0);

        let mut files = Vec::new();
        for &track in tracks {
            let path = folder.join(format!("{} {}.wav", track + 1, TRACK_NAMES[track]));
            let file = WavWriter::create(&path, SAMPLE_RATE, self.settings.format)?;
            files.push((track, file));
        }
        let mut performance = self.perform(seed);
        let (pass, passes) = if measured { (1, 2) } else { (0, 1) };
        while let Some(frame) = performance.next_tracks() {
            self.check_in(&performance, pass, passes)?;
            let gain = gain * performance.fade();
            for (track, file) in &mut files {
                file.write(frame[*track].map(|side| side * gain))?;
            }
        }
        for (_, file) in files {
            file.finish()?;
        }
        Ok((turned_down, performance.is_fading()))
    }

    /// The loudest sample of these tracks.
    fn peak(&self, seed: u64, tracks: &[usize]) -> Result<f64, ExportError> {
        let mut performance = self.perform(seed);
        let mut peak = 0.0_f64;
        while let Some(frame) = performance.next_tracks() {
            self.check_in(&performance, 0, 2)?;
            for side in tracks.iter().flat_map(|&track| frame[track]) {
                peak = peak.max(side.abs());
            }
        }
        Ok(peak)
    }

    fn perform(&self, seed: u64) -> Performance {
        let ExportSettings {
            pattern,
            bars,
            files,
            ..
        } = self.settings;
        let mut renderer = Renderer::alone(SAMPLE_RATE.into(), seed, self.project.clone());
        renderer.play(pattern);
        let audible = |track| self.project.silencing.is_audible(track);
        Performance {
            end: renderer.end_of_bar(bars),
            renderer,
            audible: std::array::from_fn(audible),
            mixed: files == WhichFiles::Mix,
            frame: 0,
            silence: 0,
        }
    }

    /// Reports progress, and stops the export if it has been cancelled.
    fn check_in(
        &self,
        performance: &Performance,
        pass: u64,
        passes: u64,
    ) -> Result<(), ExportError> {
        if !performance.frame.is_multiple_of(CHECK_EVERY) {
            return Ok(());
        }
        self.check_cancelled()?;
        // How long the tail will be isn't known, but it is soon rendered.
        let end = performance.end;
        let done = pass * end + performance.frame.min(end);
        let percent = (100 * done / (passes * end)) as u32;
        if self.shared.percent.swap(percent, Ordering::Relaxed) != percent {
            (self.on_change)();
        }
        Ok(())
    }

    fn check_cancelled(&self) -> Result<(), ExportError> {
        match self.shared.cancelled.load(Ordering::Relaxed) {
            true => Err(ExportError::Cancelled),
            false => Ok(()),
        }
    }

    /// Moves a finished file or folder to where the user will find it, and
    /// returns that place.
    fn publish(&self, from: &Path, title: &str, extension: &str) -> Result<PathBuf, ExportError> {
        self.check_cancelled()?;
        let is_folder = from.is_dir();
        let mut number = 1;
        let path = loop {
            let name = match number {
                1 => format!("{title}{extension}"),
                _ => format!("{title} ({number}){extension}"),
            };
            let path = self.folder.join(name);
            // Taking the name first, with something empty, means that nothing of
            // the user's can be replaced, even if it appears at this moment.
            let taken = match is_folder {
                true => fs::create_dir(&path),
                false => File::create_new(&path).map(drop),
            };
            match taken {
                Ok(()) => break path,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(error.into()),
            }
        };
        if let Err(error) = fs::rename(from, &path) {
            let _ = match is_folder {
                true => fs::remove_dir(&path),
                false => fs::remove_file(&path),
            };
            return Err(error.into());
        }
        Ok(path)
    }
}

/// A pattern being played from its start to the end of its tail.
struct Performance {
    renderer: Renderer,
    audible: [bool; TRACKS],
    /// Whether the effects are heard too.
    mixed: bool,
    /// How many frames have been played.
    frame: u64,
    /// The frame at which the last bar ends and the tail begins.
    end: u64,
    /// Frames since the last sound, once the tail is over.
    silence: u64,
}

impl Performance {
    /// `None` when all has been heard.
    fn next_tracks(&mut self) -> Option<[[f64; 2]; TRACKS]> {
        if self.frame == self.end {
            self.renderer.stop();
        }
        if self.frame >= self.end {
            if self.frame == self.end + LONGEST_TAIL * u64::from(SAMPLE_RATE) {
                return None;
            }
            if !self.is_ringing() {
                if !self.mixed || self.silence == SETTLING {
                    return None;
                }
                self.silence += 1;
            }
        }
        self.frame += 1;
        Some(self.renderer.next_tracks())
    }

    fn is_ringing(&self) -> bool {
        let mut tracks = (0..TRACKS).filter(|&track| self.audible[track]);
        tracks.any(|track| self.renderer.is_track_ringing(track))
            || self.mixed && self.renderer.are_effects_ringing()
    }

    /// What to multiply the latest frame by. Only the end of the longest tail
    /// fades.
    fn fade(&self) -> f64 {
        let left = self.end + LONGEST_TAIL * u64::from(SAMPLE_RATE) - self.frame;
        let share = left as f64 / (FADE * u64::from(SAMPLE_RATE)) as f64;
        // Squared, because to the ear a straight line stays loud for long and
        // then drops.
        share.min(1.0).powi(2)
    }

    fn is_fading(&self) -> bool {
        self.fade() < 1.0
    }
}

/// How much too loud for 24 bits a peak is, rounded up to a tenth of a decibel
/// so that the user can be told exactly.
fn decibels_over(peak: f64) -> f64 {
    if peak <= INT24_LOUDEST {
        return 0.0;
    }
    (200.0 * (peak / INT24_LOUDEST).log10()).ceil() / 10.0
}

/// Makes a name safe to use for a file, with room for what is added to it.
fn file_name(name: &str) -> String {
    /// In bytes. The Mac allows 255, and Windows allows at least that much.
    const LONGEST: usize = 200;
    let safe = |c: char| {
        if c.is_control() || "/:".contains(c) {
            '-'
        } else {
            c
        }
    };
    let mut name: String = name.trim_start_matches('.').chars().map(safe).collect();
    name.truncate(name.floor_char_boundary(LONGEST));
    match name.trim() {
        "" => "Untitled".into(),
        name => name.into(),
    }
}
