//! The Runpukone core: everything except the window and the sound card.
//!
//! It comes in two halves joined by lock-free queues. The [`Controller`] lives
//! with the interface and takes [`Action`]s. The [`Renderer`] lives in the
//! audio callback and produces sound.

mod autosave;
mod controller;
mod demo;
mod drive;
mod effects;
mod export;
mod glide;
mod heard_hits;
mod history;
mod kit;
mod master;
mod messages;
mod mixer;
mod pattern;
mod project;
mod project_file;
mod random;
mod recovery;
mod renderer;
mod reports;
mod sample;
mod send_effects;
mod sequencer;
mod voices;
mod wav;
mod wav_reader;

pub use autosave::Autosave;
pub use controller::{Action, Controller, State};
pub use effects::{
    DRIVE_RANGE, Delay, EFFECT_RANGE, Effects, FEEDBACK_RANGE, NoteLength, Reverb, Sends,
};
pub use export::{Export, ExportError, ExportSettings, Exported, WhichFiles};
pub use heard_hits::HeardHit;
pub use kit::{Kit, Knob};
pub use master::LIMITER_CEILING;
pub use messages::Hit;
pub use mixer::Silencing;
pub use pattern::{Pattern, Step, Track};
pub use project::Project;
pub use project_file::OpenError;
pub use recovery::{Leftover, Work};
pub use renderer::Renderer;
pub use sample::{LONGEST_SAMPLE, Sample, SampleError};
pub use wav::SampleFormat;

pub const STEPS: usize = 16;
pub const TRACKS: usize = 8;
pub const PATTERNS: usize = 16;
/// In track order.
pub const TRACK_NAMES: [&str; TRACKS] = [
    "Kick",
    "Snare",
    "Clap",
    "Closed hat",
    "Open hat",
    "Tom",
    "Rimshot",
    "Cowbell",
];
/// How many bars an export can have. At slow tempos fewer fit in a WAV file: see
/// [`ExportSettings::check_length`].
pub const EXPORT_BARS_RANGE: std::ops::RangeInclusive<u32> = 1..=999;
pub(crate) const CLOSED_HAT: usize = 3;
pub(crate) const OPEN_HAT: usize = 4;
pub const TEMPO_RANGE: std::ops::RangeInclusive<f64> = 10.0..=400.0;
pub const DEFAULT_TEMPO: f64 = 120.0;
/// How much of every two steps the first one takes, in percent. At 50 the beat
/// is straight, and above that every second step comes late.
pub const SWING_RANGE: std::ops::RangeInclusive<f64> = 50.0..=75.0;
pub const DEFAULT_SWING: f64 = 50.0;
pub const VELOCITY_RANGE: std::ops::RangeInclusive<u8> = 1..=127;
/// The velocity of a new step, and of a voice played by hand.
pub const DEFAULT_VELOCITY: u8 = 100;
/// The velocity of an accent played by hand.
pub const ACCENT_VELOCITY: u8 = 127;
/// How often a step can play when it comes up, in percent.
pub const PROBABILITY_RANGE: std::ops::RangeInclusive<u8> = 0..=100;
/// How many hits a step can hold.
pub const RATCHET_RANGE: std::ops::RangeInclusive<u8> = 1..=4;

/// Creates both halves of a core that renders at `sample_rate`.
pub fn new_core(sample_rate: f64) -> (Controller, Renderer) {
    new_core_with_seed(sample_rate, random::new_seed())
}

/// Like [`new_core`], but the seed decides which steps with a probability play,
/// so that the same actions always give the same audio.
pub fn new_core_with_seed(sample_rate: f64, seed: u64) -> (Controller, Renderer) {
    let (command_tx, command_rx) = rtrb::RingBuffer::new(messages::COMMANDS);
    let (report_tx, report_rx) = rtrb::RingBuffer::new(messages::REPORTS);
    (
        Controller::new(command_tx, report_rx),
        Renderer::new(sample_rate, seed, command_rx, report_tx),
    )
}

/// Keeps a setting within its range. `None` if it isn't a number.
fn within(range: std::ops::RangeInclusive<f64>, value: f64) -> Option<f64> {
    let (low, high) = range.into_inner();
    value.is_finite().then(|| value.clamp(low, high))
}
