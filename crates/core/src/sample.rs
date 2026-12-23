//! Samples: sounds from WAV files that tracks can play in place of their
//! synthesized voices.

use std::error::Error;
use std::f64::consts::PI;
use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, Cursor};
use std::path::Path;
use std::sync::LazyLock;

use crate::wav_reader::{self, Recording};

/// The longest a sample can be, in seconds.
pub const LONGEST_SAMPLE: u32 = 10;
/// The sample rate that all samples are converted to when they are loaded.
pub(crate) const RATE: u32 = 48_000;
const MOST_FRAMES: usize = (LONGEST_SAMPLE * RATE) as usize;
const INT24_SCALE: f64 = 8_388_608.0;
/// Files whose loudest point is below this (-80 dB) count as silent.
const SILENCE: f64 = 1e-4;
/// A sound starts where it first comes this near to its loudest point (-40 dB).
const START: f64 = 0.01;
/// What is kept before that, faded in: 1 ms.
const LEAD: usize = RATE as usize / 1000;

/// A sound, as loud as 24 bits can hold it, so that quiet recordings don't
/// disappear beside the synthesized voices.
#[derive(Clone, PartialEq)]
pub struct Sample {
    name: String,
    /// Whole multiples of 2^-23, so that a project file, which has 24 bits,
    /// gives back exactly the same.
    audio: Box<[f32]>,
}

/// Why a file can't be loaded as a sample.
#[derive(Debug)]
pub enum SampleError {
    Unreadable(io::Error),
    NotWav,
    /// A WAV file of a kind that isn't supported.
    Unsupported,
    Damaged(&'static str),
    TooLong,
    Silent,
}

impl fmt::Display for SampleError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Unreadable(error) => write!(f, "The file can't be read: {error}."),
            Self::NotWav => write!(f, "The file isn't a WAV file."),
            Self::Unsupported => write!(
                f,
                "Runpukone can't read this kind of WAV file. It reads 16, 24 and 32-bit files, \
                 and 32-bit float."
            ),
            Self::Damaged(problem) => write!(f, "The file is damaged: {problem}."),
            Self::TooLong => write!(
                f,
                "The file is too long. A sample can last {LONGEST_SAMPLE} seconds at most."
            ),
            Self::Silent => write!(f, "The file is silent."),
        }
    }
}

impl Error for SampleError {}

/// Without the audio, which would fill the screen.
impl fmt::Debug for Sample {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Sample({:?}, {} frames)", self.name, self.audio.len())
    }
}

impl Sample {
    pub fn read(path: &Path) -> Result<Self, SampleError> {
        let file = File::open(path).map_err(SampleError::Unreadable)?;
        let end = file.metadata().map_err(SampleError::Unreadable)?.len();
        let recording = wav_reader::read(BufReader::new(file), end, LONGEST_SAMPLE)?;
        let name = path.file_stem().unwrap_or(path.as_os_str());
        Self::from_recording(name.to_string_lossy().into_owned(), &recording)
    }

    /// Reads the contents of a WAV file that isn't on the disk.
    pub fn from_wav(name: String, contents: &[u8]) -> Result<Self, SampleError> {
        let end = contents.len() as u64;
        let recording = wav_reader::read(Cursor::new(contents), end, LONGEST_SAMPLE)?;
        Self::from_recording(name, &recording)
    }

    fn from_recording(name: String, recording: &Recording) -> Result<Self, SampleError> {
        let mut audio = convert(&recording.audio, recording.sample_rate);
        let peak = audio.iter().fold(0.0_f64, |peak, x| peak.max(x.abs()));
        if peak < SILENCE {
            return Err(SampleError::Silent);
        }
        trim_start(&mut audio, START * peak);
        let scale = (INT24_SCALE - 1.0) / peak;
        Ok(Self::new(name, audio.iter().map(|x| (x * scale).round())))
    }

    /// The audio is in whole numbers of 24 bits.
    fn new(name: String, audio: impl Iterator<Item = f64>) -> Self {
        // Made before the audio callback needs it, which mustn't do that.
        LazyLock::force(&KERNEL);
        Self {
            name,
            audio: audio.map(|x| (x / INT24_SCALE) as f32).collect(),
        }
    }

    /// The name of the file it was loaded from, without the extension.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How many frames it lasts at [`RATE`].
    pub(crate) fn frames(&self) -> usize {
        self.audio.len()
    }

    /// The sound at any point, also between two frames. `speed` is how many
    /// frames are passed for each one played: above 1, what would become too
    /// high to be played is filtered out.
    pub(crate) fn at(&self, position: f64, speed: f64) -> f64 {
        if speed == 1.0 && position.fract() == 0.0 {
            let frame = self.audio.get(position as usize);
            return frame.copied().unwrap_or(0.0).into();
        }
        interpolate(&self.audio, position, speed)
    }

    /// The audio as 24-bit whole numbers, for a project file.
    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let whole = |x: &f32| (f64::from(*x) * INT24_SCALE) as i32;
        let bytes = self.audio.iter().map(|x| whole(x).to_le_bytes());
        bytes.flat_map(|[a, b, c, _]| [a, b, c]).collect()
    }

    /// The opposite of [`Self::to_bytes`]. The error says what is wrong.
    pub(crate) fn from_bytes(name: String, bytes: &[u8]) -> Result<Self, String> {
        let frames = bytes.len() / 3;
        if !bytes.len().is_multiple_of(3) || !(1..=MOST_FRAMES).contains(&frames) {
            return Err(format!("the sample {name:?} has a wrong length"));
        }
        // Read as the top of 32 bits, so that the sign comes along.
        let whole = |x: &[u8]| i32::from_le_bytes([0, x[0], x[1], x[2]]) >> 8;
        let audio = bytes.chunks_exact(3).map(|x| f64::from(whole(x)));
        Ok(Self::new(name, audio))
    }
}

/// Takes away what comes before the sound reaches `threshold`. Many recordings
/// start some milliseconds before the hit, which would then be heard late.
fn trim_start(audio: &mut Vec<f64>, threshold: f64) {
    let start = audio.iter().position(|x| x.abs() >= threshold);
    let Some(cut @ 1..) = start.map(|start| start.saturating_sub(LEAD)) else {
        return;
    };
    audio.drain(..cut);
    for (i, x) in audio.iter_mut().take(LEAD).enumerate() {
        *x *= i as f64 / LEAD as f64;
    }
}

/// Converts to [`RATE`].
fn convert(audio: &[f64], sample_rate: u32) -> Vec<f64> {
    if sample_rate == RATE {
        return audio.to_vec();
    }
    let speed = f64::from(sample_rate) / f64::from(RATE);
    let frames = ((audio.len() as f64 / speed).ceil() as usize).min(MOST_FRAMES);
    (0..frames)
        .map(|frame| interpolate(audio, frame as f64 * speed, speed))
        .collect()
}

/// How far [`KERNEL`] reaches to each side, in frames.
const REACH: usize = 8;
/// Points of [`KERNEL`] to a frame. Between them it is taken as straight.
const FINENESS: usize = 512;

/// One half of a windowed sinc: how much a frame counts at each distance from
/// the point that is asked for. The other half is its mirror image.
static KERNEL: LazyLock<Box<[f64]>> = LazyLock::new(|| {
    /// The shape of the Kaiser window: about -70 dB beside the passband.
    const BETA: f64 = 7.0;
    let point = |i: usize| {
        let x = i as f64 / FINENESS as f64;
        let sinc = if i == 0 {
            1.0
        } else {
            (PI * x).sin() / (PI * x)
        };
        let edge = x / REACH as f64;
        sinc * bessel(BETA * (1.0 - edge * edge).max(0.0).sqrt()) / bessel(BETA)
    };
    // One more point, so that the last one has another after it.
    (0..=REACH * FINENESS + 1).map(point).collect()
});

/// The modified Bessel function of the first kind and order 0.
fn bessel(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..40 {
        term *= (x / 2.0 / f64::from(i)).powi(2);
        sum += term;
    }
    sum
}

fn interpolate<T: Copy + Into<f64>>(audio: &[T], position: f64, speed: f64) -> f64 {
    let stretch = speed.max(1.0);
    let reach = REACH as f64 * stretch;
    let first = (position - reach).ceil().max(0.0) as usize;
    let end = ((position + reach).floor() + 1.0).max(0.0) as usize;
    let Some(near) = audio.get(first..end.min(audio.len())) else {
        return 0.0;
    };
    let kernel = &**KERNEL;
    let mut sum = 0.0;
    for (i, &sample) in near.iter().enumerate() {
        let distance = ((first + i) as f64 - position).abs() / stretch * FINENESS as f64;
        let point = distance as usize;
        let here = kernel[point];
        sum += sample.into() * (here + (kernel[point + 1] - here) * (distance - point as f64));
    }
    sum / stretch
}
