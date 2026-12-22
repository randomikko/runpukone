use crate::kit::Knob;

/// What the controller tells the renderer.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Command {
    /// `run` numbers each press of play, so that reports can be told apart.
    Play {
        run: u64,
    },
    Stop,
    SetTempo(f64),
    SetStep {
        track: usize,
        step: usize,
        on: bool,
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
}

/// What the renderer tells the controller.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Report {
    StepStarted { run: u64, frame: u64, step: usize },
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
}
