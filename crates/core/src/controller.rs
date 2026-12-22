use std::collections::VecDeque;
use std::io;
use std::path::Path;

use rtrb::{Consumer, Producer};

use crate::demo;
use crate::effects::{DRIVE_RANGE, Delay, Effects, Reverb, Sends};
use crate::history::History;
use crate::kit::Knob;
use crate::messages::{Command, Hit, Report};
use crate::pattern::Step;
use crate::project::Project;
use crate::project_file::OpenError;
use crate::{
    ACCENT_VELOCITY, DEFAULT_VELOCITY, PROBABILITY_RANGE, RATCHET_RANGE, STEPS, SWING_RANGE,
    TEMPO_RANGE, TRACKS, VELOCITY_RANGE,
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
    /// step nearest to what is being heard. It replaces the velocity of a step
    /// that is already on.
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
    /// Takes back the latest edit to the project. Playback goes on, and so does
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
    /// The step being heard right now on each track, while playing.
    pub playheads: Option<[usize; TRACKS]>,
}

/// A step that the renderer has started.
#[derive(Clone, Copy)]
struct StartedStep {
    /// Counted from the start of the run, across bars.
    number: u64,
    frame: u64,
    playheads: [usize; TRACKS],
}

/// The interface's half of the core.
pub struct Controller {
    commands: Producer<Command>,
    /// Commands that did not fit in the queue, waiting for the next chance.
    unsent: VecDeque<Command>,
    reports: Consumer<Report>,
    hits: Vec<Hit>,
    /// The latest step to have been heard in this run.
    heard_step: Option<StartedStep>,
    /// Steps that have been rendered but not heard yet.
    coming_steps: VecDeque<StartedStep>,
    /// When the first step that hasn't been rendered yet will start.
    next_frame: u64,
    /// The frame that was being heard at the latest update.
    heard: u64,
    run: u64,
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
            unsent: VecDeque::new(),
            reports,
            hits: Vec::new(),
            heard_step: None,
            coming_steps: VecDeque::new(),
            next_frame: 0,
            heard: 0,
            run: 0,
            state: State {
                playing: false,
                recording: false,
                project: Project::default(),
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
                self.clear_playheads();
                self.run += 1;
                self.state.playing = true;
                self.send(Command::Play { run: self.run });
            }
            Action::Stop => {
                self.clear_playheads();
                self.state.playing = false;
                self.state.recording = false;
                self.send(Command::Stop);
            }
            Action::SetTempo(bpm) => {
                if bpm.is_finite() {
                    let bpm = bpm.clamp(*TEMPO_RANGE.start(), *TEMPO_RANGE.end());
                    self.state.project.tempo = bpm;
                    self.send(Command::SetTempo(bpm));
                }
            }
            Action::SetSwing(percent) => {
                if percent.is_finite() {
                    let percent = percent.clamp(*SWING_RANGE.start(), *SWING_RANGE.end());
                    self.state.project.swing = percent;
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
            Action::SetProbability {
                track,
                step,
                probability,
            } => {
                let (min, max) = PROBABILITY_RANGE.into_inner();
                let probability = probability.clamp(min, max);
                self.edit_step(track, step, |step| step.probability = probability);
            }
            Action::SetRatchet {
                track,
                step,
                ratchet,
            } => {
                let ratchet = ratchet.clamp(*RATCHET_RANGE.start(), *RATCHET_RANGE.end());
                self.edit_step(track, step, |step| step.ratchet = ratchet);
            }
            Action::SetTrackLength { track, length } => {
                let length = length.clamp(1, STEPS);
                self.state.project.pattern.tracks[track].length = length;
                self.send(Command::SetTrackLength { track, length });
            }
            Action::PlayVoice { track } => self.play_by_hand(track, DEFAULT_VELOCITY),
            Action::PlayAccent { track } => self.play_by_hand(track, ACCENT_VELOCITY),
            Action::ToggleRecording => self.state.recording = !self.state.recording,
            Action::SetKnob { track, knob, value } => {
                assert!(
                    Knob::of(track).contains(&knob),
                    "track {track} has no {knob:?}"
                );
                if value.is_finite() {
                    self.state.project.kit.set(track, knob, value);
                    let value = self.state.project.kit.get(track, knob);
                    self.send(Command::SetKnob { track, knob, value });
                }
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
                if drive.is_finite() {
                    let drive = drive.clamp(*DRIVE_RANGE.start(), *DRIVE_RANGE.end());
                    self.state.project.effects.drive = drive;
                    self.send(Command::SetDrive(drive));
                }
            }
            Action::BeginEdit => self.history.begin(&self.state.project),
            Action::EndEdit => self.history.end(&self.state.project),
            Action::Undo => {
                if let Some(project) = self.history.undo(&self.state.project) {
                    self.set_project(project);
                }
            }
            Action::Redo => {
                if let Some(project) = self.history.redo(&self.state.project) {
                    self.set_project(project);
                }
            }
        }
        let taking = self.state.playing && self.state.recording;
        self.history.set_taking(taking, &self.state.project);
        self.history.follow(&self.state.project);
    }

    /// Makes the project as it is now the furthest that undo goes back, as
    /// when it has just been opened or created.
    pub fn clear_history(&mut self) {
        self.history.clear(&self.state.project);
    }

    /// Starts an empty project, dropping any unsaved changes.
    pub fn new_project(&mut self) {
        self.replace_project(Project::default());
    }

    /// Starts from the demo beat, dropping any unsaved changes.
    pub fn load_demo(&mut self) {
        self.replace_project(demo::project());
    }

    /// Opens a project file, dropping any unsaved changes. If that fails,
    /// nothing changes.
    pub fn open(&mut self, path: &Path) -> Result<(), OpenError> {
        self.replace_project(Project::read(path)?);
        Ok(())
    }

    /// Goes on with work that was never saved, and so is unsaved from the start.
    pub(crate) fn restore(&mut self, project: Project) {
        self.replace_project(project);
        self.saved = None;
    }

    /// Saves the project as a file. If that fails, a file that was there
    /// before is still there as it was.
    pub fn save(&mut self, path: &Path) -> io::Result<()> {
        self.state.project.write(path)?;
        self.saved = Some(self.state.project.clone());
        Ok(())
    }

    /// Whether the project differs from the one last saved, opened or started.
    pub fn has_unsaved_changes(&self) -> bool {
        self.saved.as_ref() != Some(&self.state.project)
    }

    /// Takes in what the renderer has reported. `heard` is the frame now
    /// coming out of the speakers, which trails what has been rendered.
    pub fn update(&mut self, heard: u64) {
        self.send_waiting();
        while let Ok(report) = self.reports.pop() {
            match report {
                Report::StepStarted {
                    run,
                    number,
                    frame,
                    next_frame,
                    playheads,
                } => {
                    if self.state.playing && run == self.run {
                        self.next_frame = next_frame;
                        self.coming_steps.push_back(StartedStep {
                            number,
                            frame,
                            playheads,
                        });
                    }
                }
                Report::NextStepMoved { run, next_frame } => {
                    if run == self.run {
                        self.next_frame = next_frame;
                    }
                }
                Report::Hit(hit) => self.hits.push(hit),
            }
        }
        self.heard = heard;
        while let Some(&step) = self.coming_steps.front()
            && step.frame <= heard
        {
            self.heard_step = Some(step);
            self.state.playheads = Some(step.playheads);
            self.coming_steps.pop_front();
        }
    }

    /// The hits reported since the last call.
    pub fn take_hits(&mut self) -> Vec<Hit> {
        std::mem::take(&mut self.hits)
    }

    /// Changes to another project, telling the renderer only what differs.
    /// Playback goes on.
    fn set_project(&mut self, project: Project) {
        let old = std::mem::replace(&mut self.state.project, project.clone());
        // Taken apart so that a new field can't be forgotten here.
        let Project {
            tempo,
            swing,
            pattern,
            kit,
            silencing,
            effects,
        } = project;
        let Effects {
            sends,
            reverb,
            delay,
            drive,
        } = effects;
        if tempo != old.tempo {
            self.send(Command::SetTempo(tempo));
        }
        if swing != old.swing {
            self.send(Command::SetSwing(swing));
        }
        if reverb != old.effects.reverb {
            self.send(Command::SetReverb(reverb));
        }
        if delay != old.effects.delay {
            self.send(Command::SetDelay(delay));
        }
        if drive != old.effects.drive {
            self.send(Command::SetDrive(drive));
        }
        for track in 0..TRACKS {
            let (to, from) = (&pattern.tracks[track], &old.pattern.tracks[track]);
            for (step, to) in to.steps.into_iter().enumerate() {
                if to != from.steps[step] {
                    self.send(Command::SetStep { track, step, to });
                }
            }
            if to.length != from.length {
                let length = to.length;
                self.send(Command::SetTrackLength { track, length });
            }
            for &knob in Knob::of(track) {
                let value = kit.get(track, knob);
                if value != old.kit.get(track, knob) {
                    self.send(Command::SetKnob { track, knob, value });
                }
            }
            let on = silencing.muted[track];
            if on != old.silencing.muted[track] {
                self.send(Command::SetMute { track, on });
            }
            let on = silencing.soloed[track];
            if on != old.silencing.soloed[track] {
                self.send(Command::SetSolo { track, on });
            }
            let sends = sends[track];
            if sends != old.effects.sends[track] {
                self.send(Command::SetSends { track, sends });
            }
        }
    }

    fn edit_step(&mut self, track: usize, step: usize, edit: impl FnOnce(&mut Step)) {
        let to = &mut self.state.project.pattern.tracks[track].steps[step];
        edit(to);
        let to = *to;
        self.send(Command::SetStep { track, step, to });
    }

    fn play_by_hand(&mut self, track: usize, velocity: u8) {
        assert!(track < TRACKS, "no track {track}");
        let recorded = self.state.recording && self.state.playing;
        let number = recorded.then(|| self.nearest_step());
        self.send(Command::PlayVoice {
            track,
            velocity,
            instead_of: number,
        });
        if let Some(number) = number {
            self.record(track, number, velocity);
        }
    }

    /// Puts a hit on the grid, on the step that the track is on when step
    /// `number` of the run plays.
    fn record(&mut self, track: usize, number: u64, velocity: u8) {
        let length = self.state.project.pattern.tracks[track].length as u64;
        let step = (number % length) as usize;
        self.edit_step(track, step, |step| {
            step.on = true;
            step.velocity = velocity;
        });
    }

    /// The number of the step whose start is nearest in time to what is being
    /// heard.
    fn nearest_step(&self) -> u64 {
        // Before the first step is heard, that is the only one near.
        let Some(latest) = self.heard_step else {
            return 0;
        };
        let next = self.coming_steps.front();
        let next_frame = next.map_or(self.next_frame, |step| step.frame);
        let since = self.heard.abs_diff(latest.frame);
        let until = self.heard.abs_diff(next_frame);
        latest.number + u64::from(until < since)
    }

    /// Starts over with another project. All ways to do that come through here.
    fn replace_project(&mut self, project: Project) {
        self.state.recording = false;
        self.history.set_taking(false, &self.state.project);
        self.set_project(project);
        self.clear_history();
        self.saved = Some(self.state.project.clone());
    }

    fn clear_playheads(&mut self) {
        self.heard_step = None;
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
