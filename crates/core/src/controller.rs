mod editing;
mod files;
mod playback;
mod queue;

use std::collections::VecDeque;
use std::sync::Arc;

use rtrb::{Consumer, Producer};

use crate::effects::{DRIVE_RANGE, Delay, Reverb, Sends};
use crate::heard_hits::HeardHits;
use crate::history::History;
use crate::kit::Knob;
use crate::messages::{Command, Hit, Report, RunStep};
use crate::pattern::Pattern;
use crate::project::Project;
use crate::sample::Sample;
use crate::{
    ACCENT_VELOCITY, DEFAULT_VELOCITY, PATTERNS, PROBABILITY_RANGE, RATCHET_RANGE, STEPS,
    SWING_RANGE, TEMPO_RANGE, TRACKS, VELOCITY_RANGE, within,
};

/// The one that a project opens with.
const FIRST_PATTERN: usize = 0;

/// Everything a person can do to the drum machine.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// Starts from step 1. While stopped, it starts the pattern that is shown,
    /// and while playing, the one that was chosen last.
    Play,
    /// While following playback, goes to the pattern that was chosen last.
    /// Otherwise the shown pattern stays, and is the one that plays next.
    Stop,
    /// Beats per minute, kept within [`TEMPO_RANGE`].
    SetTempo(f64),
    /// In percent, kept within [`SWING_RANGE`].
    SetSwing(f64),
    /// Chooses a pattern, counted from 0. While playing, it is queued and starts
    /// at the end of the bar, and choosing the one that is playing cancels
    /// whichever was queued. If the audio has already been rendered past the end
    /// of the bar, it starts a bar later. While stopped, it is shown at once.
    ChoosePattern(usize),
    /// Shows a pattern, counted from 0, so that it can be edited, and leaves
    /// playback and the queued pattern alone. The grid then stays on it,
    /// whichever pattern plays, until [`Action::FollowPlayback`].
    ShowPattern(usize),
    /// Shows the pattern being heard from now on, as at the start.
    FollowPlayback,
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
    /// How often the step plays when it comes up, in percent, kept within
    /// [`PROBABILITY_RANGE`]. That is decided once each time, for all hits of a
    /// ratchet.
    SetProbability {
        track: usize,
        step: usize,
        probability: u8,
    },
    /// How many hits the step holds, kept within [`RATCHET_RANGE`]. If the step
    /// is just being played, it goes on as it started.
    SetRatchet {
        track: usize,
        step: usize,
        ratchet: u8,
    },
    /// Kept from 1 to [`STEPS`]. Steps beyond it are kept but don't play.
    SetTrackLength {
        track: usize,
        length: usize,
    },
    /// Plays a track's voice right away, whether or not the pattern is playing.
    ///
    /// If it is playing and recording is on, the hit is also recorded on the
    /// step nearest to what is being heard, also when another pattern is shown.
    /// It replaces the velocity of a step that is already on, and turns on one
    /// that is off as a single hit with a probability of 100%.
    PlayVoice {
        track: usize,
    },
    /// The same with the velocity of an accent.
    PlayAccent {
        track: usize,
    },
    /// Turns recording on or off. Also possible while stopped, to record from
    /// the start. [`Action::Stop`] turns it off.
    ///
    /// Undo treats everything done while recording and playing, a take, as one
    /// edit.
    ToggleRecording,
    /// Turns one of the knobs that the track has now, see [`Kit::knobs`], within
    /// [`Knob::range`].
    ///
    /// [`Kit::knobs`]: crate::Kit::knobs
    SetKnob {
        track: usize,
        knob: Knob,
        value: f64,
    },
    /// Goes back from a sample to the synthesized voice, as it was before
    /// [`Controller::load_sample`].
    RemoveSample {
        track: usize,
    },
    ToggleMute {
        track: usize,
    },
    ToggleSolo {
        track: usize,
    },
    /// Sets how much of a track goes to the reverb and the delay. In this and
    /// the other effects settings, each number is kept within its range.
    SetSends {
        track: usize,
        sends: Sends,
    },
    SetReverb(Reverb),
    SetDelay(Delay),
    /// Distortion of the whole beat, kept within [`DRIVE_RANGE`].
    SetDrive(f64),
    /// Starts an edit made of several actions, such as a drag. Undo treats
    /// everything up to [`Action::EndEdit`] as one edit. Edits don't nest:
    /// beginning another one ends this one.
    BeginEdit,
    EndEdit,
    /// Takes back the latest edit to the project, and shows the pattern that it
    /// changes, unless the grid is following playback: see also
    /// [`Controller::take_changed_unseen`]. Playback goes on, and so does
    /// recording: during a take this takes back what it has done so far.
    Undo,
    /// Brings back the latest edit that was undone, unless the project has been
    /// edited since.
    Redo,
}

/// What the interface draws.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub playing: bool,
    /// Whether voices played by hand are recorded while playing.
    pub recording: bool,
    pub project: Project,
    /// The pattern that is shown and edited, counted from 0.
    pub pattern: usize,
    /// Whether the pattern being heard is the one shown, whenever playing.
    pub following: bool,
    /// The pattern being heard, while playing.
    pub playing_pattern: Option<usize>,
    /// The pattern that is heard next, if it is another one.
    pub queued: Option<usize>,
    /// The step being heard right now on each track, while the shown pattern is
    /// playing.
    pub playheads: Option<[usize; TRACKS]>,
}

impl State {
    /// The pattern that is shown and edited.
    pub fn shown_pattern(&self) -> &Pattern {
        &self.project.patterns[self.pattern]
    }
}

/// A step that the renderer has started.
#[derive(Clone, Copy)]
struct StartedStep {
    step: RunStep,
    frame: u64,
    playheads: [usize; TRACKS],
}

/// The interface's half of the core.
pub struct Controller {
    commands: Producer<Command>,
    /// The commands of the action being applied.
    batch: Vec<Command>,
    /// Batches that did not fit in the queue, waiting for the next chance.
    unsent: VecDeque<Vec<Command>>,
    /// Every sample that the renderer may still have.
    lent: Vec<Arc<Sample>>,
    reports: Consumer<Report>,
    hits: Vec<Hit>,
    heard_hits: HeardHits,
    /// The latest step to have been heard in this run.
    heard_step: Option<StartedStep>,
    /// Steps that have been rendered but not heard yet.
    coming_steps: VecDeque<StartedStep>,
    /// When the first step that hasn't been rendered yet will start.
    next_frame: u64,
    /// The frame that was being heard at the latest update.
    heard: u64,
    run: u64,
    /// Counts the projects that have been opened or started.
    project: u64,
    /// The latest pattern to have been chosen: the one that is shown, or one that
    /// is still to be heard.
    chosen: usize,
    changed_unseen: Vec<usize>,
    state: State,
    /// The project as it was last saved, opened or started. Restored work has
    /// not been any of those.
    saved: Option<Project>,
    history: History,
}

impl Controller {
    pub(crate) fn new(commands: Producer<Command>, reports: Consumer<Report>) -> Self {
        Self {
            commands,
            batch: Vec::new(),
            unsent: VecDeque::new(),
            lent: Vec::new(),
            reports,
            hits: Vec::new(),
            heard_hits: HeardHits::new(),
            heard_step: None,
            coming_steps: VecDeque::new(),
            next_frame: 0,
            heard: 0,
            run: 0,
            project: 0,
            chosen: 0,
            changed_unseen: Vec::new(),
            state: State {
                playing: false,
                recording: false,
                project: Project::default(),
                pattern: 0,
                following: true,
                playing_pattern: None,
                queued: None,
                playheads: None,
            },
            saved: Some(Project::default()),
            history: History::new(Project::default()),
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Play => {
                self.forget_heard();
                self.run += 1;
                self.state.playing = true;
                self.hear_pattern(self.chosen);
                self.send(Command::Play {
                    run: self.run,
                    pattern: self.chosen,
                });
            }
            Action::Stop => {
                self.forget_heard();
                self.state.playing = false;
                self.state.recording = false;
                self.state.playing_pattern = None;
                self.state.queued = None;
                self.show_pattern(if self.state.following {
                    self.chosen
                } else {
                    self.state.pattern
                });
                self.send(Command::Stop);
            }
            Action::SetTempo(bpm) => {
                if let Some(bpm) = within(TEMPO_RANGE, bpm) {
                    self.state.project.tempo = bpm;
                    self.send(Command::SetTempo(bpm));
                }
            }
            Action::SetSwing(percent) => {
                if let Some(percent) = within(SWING_RANGE, percent) {
                    self.state.project.swing = percent;
                    self.send(Command::SetSwing(percent));
                }
            }
            Action::ChoosePattern(pattern) => {
                assert!(pattern < PATTERNS, "no pattern {pattern}");
                self.choose_pattern(pattern);
            }
            Action::ShowPattern(pattern) => {
                assert!(pattern < PATTERNS, "no pattern {pattern}");
                self.state.following = false;
                self.show_pattern(pattern);
            }
            Action::FollowPlayback => {
                self.state.following = true;
                if let Some(playing) = self.state.playing_pattern {
                    self.show_pattern(playing);
                }
            }
            Action::ToggleStep { track, step } => {
                self.edit_step(self.state.pattern, track, step, |step| step.on = !step.on);
            }
            Action::SetVelocity {
                track,
                step,
                velocity,
            } => {
                let velocity = velocity.clamp(*VELOCITY_RANGE.start(), *VELOCITY_RANGE.end());
                self.edit_step(self.state.pattern, track, step, |step| {
                    step.velocity = velocity
                });
            }
            Action::SetProbability {
                track,
                step,
                probability,
            } => {
                let (min, max) = PROBABILITY_RANGE.into_inner();
                let probability = probability.clamp(min, max);
                self.edit_step(self.state.pattern, track, step, |step| {
                    step.probability = probability
                });
            }
            Action::SetRatchet {
                track,
                step,
                ratchet,
            } => {
                let ratchet = ratchet.clamp(*RATCHET_RANGE.start(), *RATCHET_RANGE.end());
                self.edit_step(self.state.pattern, track, step, |step| {
                    step.ratchet = ratchet
                });
            }
            Action::SetTrackLength { track, length } => {
                let length = length.clamp(1, STEPS);
                let pattern = self.state.pattern;
                self.state.project.patterns[pattern].tracks[track].length = length;
                self.send(Command::SetTrackLength {
                    pattern,
                    track,
                    length,
                });
            }
            Action::PlayVoice { track } => self.play_by_hand(track, DEFAULT_VELOCITY),
            Action::PlayAccent { track } => self.play_by_hand(track, ACCENT_VELOCITY),
            Action::ToggleRecording => self.state.recording = !self.state.recording,
            Action::SetKnob { track, knob, value } => {
                assert!(
                    self.state.project.kit.knobs(track).contains(&knob),
                    "track {track} has no {knob:?}"
                );
                if let Some(value) = within(knob.range(), value) {
                    self.state.project.kit.set(track, knob, value);
                    self.send(Command::SetKnob { track, knob, value });
                }
            }
            Action::RemoveSample { track } => {
                self.state.project.kit.set_sampled(track, None);
                self.send_sound(track);
            }
            Action::ToggleMute { track } => {
                let on = !self.state.project.silencing.muted[track];
                self.state.project.silencing.muted[track] = on;
                self.send(Command::SetMute { track, on });
            }
            Action::ToggleSolo { track } => {
                let on = !self.state.project.silencing.soloed[track];
                self.state.project.silencing.soloed[track] = on;
                self.send(Command::SetSolo { track, on });
            }
            Action::SetSends { track, sends } => {
                if let Some(sends) = sends.within_range() {
                    self.state.project.effects.sends[track] = sends;
                    self.send(Command::SetSends { track, sends });
                }
            }
            Action::SetReverb(reverb) => {
                if let Some(reverb) = reverb.within_range() {
                    self.state.project.effects.reverb = reverb;
                    self.send(Command::SetReverb(reverb));
                }
            }
            Action::SetDelay(delay) => {
                if let Some(delay) = delay.within_range() {
                    self.state.project.effects.delay = delay;
                    self.send(Command::SetDelay(delay));
                }
            }
            Action::SetDrive(drive) => {
                if let Some(drive) = within(DRIVE_RANGE, drive) {
                    self.state.project.effects.drive = drive;
                    self.send(Command::SetDrive(drive));
                }
            }
            Action::BeginEdit => self.history.begin(&self.state.project),
            Action::EndEdit => self.history.end(&self.state.project),
            Action::Undo => {
                if let Some(project) = self.history.undo(&self.state.project) {
                    self.go_to(project);
                }
            }
            Action::Redo => {
                if let Some(project) = self.history.redo(&self.state.project) {
                    self.go_to(project);
                }
            }
        }
        self.finish_action();
    }

    /// To be called after everything that may have changed the project.
    fn finish_action(&mut self) {
        let taking = self.state.playing && self.state.recording;
        self.history.set_taking(taking, &self.state.project);
        self.history.follow(&self.state.project);
        self.send_batch();
    }
}
