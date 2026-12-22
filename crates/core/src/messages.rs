use crate::TRACKS;
use crate::kit::Knob;
use crate::pattern::{Pattern, Step};

/// What the controller tells the renderer.
#[derive(Clone, Copy, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "the renderer would have to free a box, which it must not"
)]
pub(crate) enum Command {
    /// `run` numbers each press of play, so that reports can be told apart.
    Play {
        run: u64,
    },
    Stop,
    SetTempo(f64),
    SetSwing(f64),
    SetStep {
        pattern: usize,
        track: usize,
        step: usize,
        to: Step,
    },
    /// Sets all steps and track lengths of a pattern at once.
    SetPattern {
        pattern: usize,
        to: Pattern,
    },
    SetTrackLength {
        pattern: usize,
        track: usize,
        length: usize,
    },
    PlayVoice {
        track: usize,
        velocity: u8,
        /// The number of a step that this hit takes the place of, counted from
        /// the start of the run. If it hasn't started yet, the track is silent
        /// on it. Said here and not in a command of its own, because the step
        /// might start between two commands.
        instead_of: Option<u64>,
    },
    SetKnob {
        track: usize,
        knob: Knob,
        value: f64,
    },
    SetMute {
        track: usize,
        on: bool,
    },
    SetSolo {
        track: usize,
        on: bool,
    },
}

/// What the renderer tells the controller.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Report {
    StepStarted {
        run: u64,
        /// Counted from the start of the run, across bars.
        number: u64,
        frame: u64,
        /// When the step after it will start, as things are now.
        next_frame: u64,
        /// The step that each track is now on.
        playheads: [usize; TRACKS],
    },
    /// The step after the latest one will start at another time than was said,
    /// because the tempo or the sample rate has changed.
    NextStepMoved {
        run: u64,
        next_frame: u64,
    },
    Hit(Hit),
}

/// A voice being struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Sample position, counted from the first frame ever rendered.
    pub frame: u64,
    pub track: usize,
    /// The step that held the hit, or `None` if the voice was played by hand.
    pub step: Option<usize>,
    pub velocity: u8,
}
