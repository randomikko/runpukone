use std::collections::VecDeque;

use rtrb::{Consumer, Producer};

use crate::kit::{Kit, Knob};
use crate::messages::{Command, Hit, Report};
use crate::mixer::Silencing;
use crate::pattern::{Pattern, Step};
use crate::{
    DEFAULT_SWING, DEFAULT_TEMPO, STEPS, SWING_RANGE, TEMPO_RANGE, TRACKS, VELOCITY_RANGE,
};

/// Everything a person can do to the drum machine.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// Starts from step 1, also when already playing.
    Play,
    Stop,
    /// Beats per minute, kept within [`TEMPO_RANGE`].
    SetTempo(f64),
    /// In percent, kept within [`SWING_RANGE`].
    SetSwing(f64),
    ToggleStep {
        track: usize,
        step: usize,
    },
    /// Kept within [`VELOCITY_RANGE`]. Doesn't turn the step on or off.
    SetVelocity {
        track: usize,
        step: usize,
        velocity: u8,
    },
    /// Kept from 1 to [`STEPS`]. Steps beyond it are kept but don't play.
    SetTrackLength {
        track: usize,
        length: usize,
    },
    /// Plays a track's voice right away, whether or not the pattern is playing.
    PlayVoice {
        track: usize,
    },
    /// Turns a knob that the track's voice has, within [`Knob::range`].
    SetKnob {
        track: usize,
        knob: Knob,
        value: f64,
    },
    ToggleMute {
        track: usize,
    },
    ToggleSolo {
        track: usize,
    },
}

/// What the interface draws.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub playing: bool,
    pub tempo: f64,
    pub swing: f64,
    pub pattern: Pattern,
    pub kit: Kit,
    pub silencing: Silencing,
    /// The step being heard right now on each track, while playing.
    pub playheads: Option<[usize; TRACKS]>,
}

/// The interface's half of the core.
pub struct Controller {
    commands: Producer<Command>,
    /// Commands that did not fit in the queue, waiting for the next chance.
    unsent: VecDeque<Command>,
    reports: Consumer<Report>,
    hits: Vec<Hit>,
    /// Steps that have been rendered but not heard yet: (frame, each
    /// track's step).
    coming_steps: VecDeque<(u64, [usize; TRACKS])>,
    run: u64,
    state: State,
}

impl Controller {
    pub(crate) fn new(commands: Producer<Command>, reports: Consumer<Report>) -> Self {
        Self {
            commands,
            unsent: VecDeque::new(),
            reports,
            hits: Vec::new(),
            coming_steps: VecDeque::new(),
            run: 0,
            state: State {
                playing: false,
                tempo: DEFAULT_TEMPO,
                swing: DEFAULT_SWING,
                pattern: Pattern::EMPTY,
                kit: Kit::default(),
                silencing: Silencing::default(),
                playheads: None,
            },
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Play => {
                self.clear_playheads();
                self.run += 1;
                self.state.playing = true;
                self.send(Command::Play { run: self.run });
            }
            Action::Stop => {
                self.clear_playheads();
                self.state.playing = false;
                self.send(Command::Stop);
            }
            Action::SetTempo(bpm) => {
                if bpm.is_finite() {
                    let bpm = bpm.clamp(*TEMPO_RANGE.start(), *TEMPO_RANGE.end());
                    self.state.tempo = bpm;
                    self.send(Command::SetTempo(bpm));
                }
            }
            Action::SetSwing(percent) => {
                if percent.is_finite() {
                    let percent = percent.clamp(*SWING_RANGE.start(), *SWING_RANGE.end());
                    self.state.swing = percent;
                    self.send(Command::SetSwing(percent));
                }
            }
            Action::ToggleStep { track, step } => {
                self.edit_step(track, step, |step| step.on = !step.on);
            }
            Action::SetVelocity {
                track,
                step,
                velocity,
            } => {
                let velocity = velocity.clamp(*VELOCITY_RANGE.start(), *VELOCITY_RANGE.end());
                self.edit_step(track, step, |step| step.velocity = velocity);
            }
            Action::SetTrackLength { track, length } => {
                let length = length.clamp(1, STEPS);
                self.state.pattern.tracks[track].length = length;
                self.send(Command::SetTrackLength { track, length });
            }
            Action::PlayVoice { track } => {
                assert!(track < TRACKS, "no track {track}");
                self.send(Command::PlayVoice { track });
            }
            Action::SetKnob { track, knob, value } => {
                assert!(
                    Knob::of(track).contains(&knob),
                    "track {track} has no {knob:?}"
                );
                if value.is_finite() {
                    self.state.kit.set(track, knob, value);
                    let value = self.state.kit.get(track, knob);
                    self.send(Command::SetKnob { track, knob, value });
                }
            }
            Action::ToggleMute { track } => {
                let on = !self.state.silencing.muted[track];
                self.state.silencing.muted[track] = on;
                self.send(Command::SetMute { track, on });
            }
            Action::ToggleSolo { track } => {
                let on = !self.state.silencing.soloed[track];
                self.state.silencing.soloed[track] = on;
                self.send(Command::SetSolo { track, on });
            }
        }
    }

    /// Takes in what the renderer has reported. `heard` is the frame now
    /// coming out of the speakers, which trails what has been rendered.
    pub fn update(&mut self, heard: u64) {
        self.send_waiting();
        while let Ok(report) = self.reports.pop() {
            match report {
                Report::StepStarted {
                    run,
                    frame,
                    playheads,
                } => {
                    if self.state.playing && run == self.run {
                        self.coming_steps.push_back((frame, playheads));
                    }
                }
                Report::Hit(hit) => self.hits.push(hit),
            }
        }
        while let Some(&(frame, playheads)) = self.coming_steps.front()
            && frame <= heard
        {
            self.state.playheads = Some(playheads);
            self.coming_steps.pop_front();
        }
    }

    /// The hits reported since the last call.
    pub fn take_hits(&mut self) -> Vec<Hit> {
        std::mem::take(&mut self.hits)
    }

    fn edit_step(&mut self, track: usize, step: usize, edit: impl FnOnce(&mut Step)) {
        let to = &mut self.state.pattern.tracks[track].steps[step];
        edit(to);
        let to = *to;
        self.send(Command::SetStep { track, step, to });
    }

    fn clear_playheads(&mut self) {
        self.state.playheads = None;
        self.coming_steps.clear();
    }

    fn send(&mut self, command: Command) {
        self.unsent.push_back(command);
        self.send_waiting();
    }

    fn send_waiting(&mut self) {
        while let Some(&command) = self.unsent.front() {
            if self.commands.push(command).is_err() {
                return;
            }
            self.unsent.pop_front();
        }
    }
}
