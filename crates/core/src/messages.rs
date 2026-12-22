use crate::TRACKS;
use crate::effects::{Delay, Reverb, Sends};
use crate::kit::Knob;
use crate::pattern::Step;

/// What the controller tells the renderer.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Command {
    /// `run` numbers each press of play, so that reports can be told apart.
    Play {
        run: u64,
    },
    Stop,
    SetTempo(f64),
    SetSwing(f64),
    SetStep {
        track: usize,
        step: usize,
        to: Step,
    },
    SetTrackLength {
        track: usize,
        length: usize,
    },
    PlayVoice {
        track: usize,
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
    SetSends {
        track: usize,
        sends: Sends,
    },
    SetReverb(Reverb),
    SetDelay(Delay),
}

/// What the renderer tells the controller.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Report {
    StepStarted {
        run: u64,
        frame: u64,
        /// The step that each track is now on.
        playheads: [usize; TRACKS],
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
