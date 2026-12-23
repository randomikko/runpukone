use crate::TRACKS;
use crate::effects::{Delay, Reverb, Sends};
use crate::kit::{Knob, TrackSound};
use crate::pattern::{Pattern, Step, Track};

/// How many commands fit in the queue to the renderer. One action must never
/// need more.
pub(crate) const COMMANDS: usize = 1024;

/// How many reports fit in the queue to the controller.
pub(crate) const REPORTS: usize = 4096;

/// What the controller tells the renderer.
#[derive(Clone, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "the renderer would have to free a box, which it must not"
)]
pub(crate) enum Command {
    /// `run` numbers each press of play, so that reports can be told apart.
    Play {
        run: u64,
        pattern: usize,
    },
    Stop,
    /// Changes to this pattern at the end of the bar, or stays with it if it is
    /// playing already. Replaces an earlier choice.
    ChoosePattern(usize),
    /// Says that the patterns before this were those of another project, and
    /// goes to this one at once, keeping the place in the bar. `project` numbers
    /// the projects, so that reports can be told apart.
    StartProject {
        project: u64,
        pattern: usize,
    },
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
    SetDrive(f64),
    PlayVoice {
        track: usize,
        velocity: u8,
        /// A step that this hit takes the place of. If it hasn't started yet,
        /// the track is silent on it. Said here and not in a command of its own,
        /// because the step might start between two commands.
        instead_of: Option<RunStep>,
    },
    SetKnob {
        track: usize,
        knob: Knob,
        value: f64,
    },
    /// Sets all knobs of a track's voice at once, and the sample that it plays,
    /// if any. The controller keeps the sample until the renderer has let go of
    /// it: see `Controller::send`.
    SetSound {
        track: usize,
        to: TrackSound,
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

/// A step of a run, and the pattern that is playing by then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RunStep {
    /// Counted from the start of the run, across bars and patterns.
    pub number: u64,
    pub pattern: usize,
    /// The number of the step on which the pattern started.
    pub pattern_start: u64,
}

impl RunStep {
    /// Which of its steps a track is on.
    ///
    /// That follows from the time since the pattern started alone, so a track
    /// whose length is changed and changed back is where it would have been
    /// anyway.
    pub fn on_track(self, track: &Track) -> usize {
        ((self.number - self.pattern_start) % track.length as u64) as usize
    }
}

/// What the renderer tells the controller.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Report {
    StepStarted {
        run: u64,
        project: u64,
        step: RunStep,
        frame: u64,
        /// When the step after it will start, as things are now.
        next_frame: u64,
        /// The step that each track is now on.
        playheads: [usize; TRACKS],
    },
    /// The step after the latest one will start at another time than was said,
    /// because the tempo or the sample rate has changed.
    NextStepMoved { run: u64, next_frame: u64 },
    Hit {
        hit: Hit,
        run: u64,
        project: u64,
        /// The pattern and the step on its grid that the hit belongs to, unless
        /// the track can't be heard. A hit played by hand has one if it is
        /// recorded.
        heard_on: Option<(usize, usize)>,
    },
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
