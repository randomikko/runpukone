use std::collections::VecDeque;
use std::io;
use std::path::Path;

use rtrb::{Consumer, Producer};

use crate::demo;
use crate::effects::{DRIVE_RANGE, Delay, Effects, Reverb, Sends};
use crate::heard_hits::{HeardHit, HeardHits, StepHit};
use crate::history::History;
use crate::kit::Knob;
use crate::messages::{COMMANDS, Command, Hit, Report, RunStep};
use crate::pattern::{Pattern, Step};
use crate::project::Project;
use crate::project_file::OpenError;
use crate::{
    ACCENT_VELOCITY, DEFAULT_VELOCITY, PATTERNS, PROBABILITY_RANGE, RATCHET_RANGE, STEPS,
    SWING_RANGE, TEMPO_RANGE, TRACKS, VELOCITY_RANGE,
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
                    self.go_to(project);
                }
            }
            Action::Redo => {
                if let Some(project) = self.history.redo(&self.state.project) {
                    self.go_to(project);
                }
            }
        }
        let taking = self.state.playing && self.state.recording;
        self.history.set_taking(taking, &self.state.project);
        self.history.follow(&self.state.project);
        self.send_batch();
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
        self.take_reports();
        self.heard = heard;
        while let Some(&started) = self.coming_steps.front()
            && started.frame <= heard
        {
            self.heard_step = Some(started);
            self.hear_pattern(started.step.pattern);
            self.coming_steps.pop_front();
        }
        self.state.queued = self.next_pattern();
        self.heard_hits.update(heard);
    }

    /// Takes in what the renderer has done so far, heard or not.
    fn take_reports(&mut self) {
        while let Ok(report) = self.reports.pop() {
            match report {
                Report::StepStarted {
                    run,
                    project,
                    mut step,
                    frame,
                    next_frame,
                    playheads,
                } => {
                    if self.state.playing && run == self.run {
                        self.next_frame = next_frame;
                        if project != self.project {
                            step.pattern = FIRST_PATTERN;
                        }
                        self.coming_steps.push_back(StartedStep {
                            step,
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
                Report::Hit {
                    hit,
                    run,
                    project,
                    heard_on,
                } => {
                    self.hits.push(hit);
                    if let Some((pattern, step)) = heard_on
                        && (run, project) == (self.run, self.project)
                    {
                        self.heard_hits.push(StepHit {
                            frame: hit.frame,
                            pattern,
                            track: hit.track,
                            step,
                        });
                    }
                }
            }
        }
    }

    /// The patterns that undo and redo have changed since the last call, apart
    /// from the one that was shown. The user can't see such a change unless
    /// told.
    pub fn take_changed_unseen(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.changed_unseen)
    }

    /// The hits reported since the last call.
    pub fn take_hits(&mut self) -> Vec<Hit> {
        std::mem::take(&mut self.hits)
    }

    /// The latest hit of a step in the shown pattern to have been heard since
    /// playback started. `None` if that pattern isn't playing, if the step no
    /// longer holds a hit, or if its track is silenced by mute or solo.
    pub fn heard_hit(&self, track: usize, step: usize) -> Option<HeardHit> {
        let shown = self.state.pattern;
        let on_track = &self.state.shown_pattern().tracks[track];
        // It may have been turned off or left outside the track since.
        let has_hit = on_track.steps[step].on && step < on_track.length;
        let audible = self.state.project.silencing.is_audible(track);
        if !has_hit || !audible || self.state.playing_pattern != Some(shown) {
            return None;
        }
        self.heard_hits.get(shown, track, step)
    }

    /// Changes to another project, telling the renderer only what differs.
    /// Playback goes on.
    fn set_project(&mut self, project: Project) {
        let old = std::mem::replace(&mut self.state.project, project.clone());
        // Taken apart so that a new field can't be forgotten here.
        let Project {
            tempo,
            swing,
            patterns,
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
        for (pattern, to) in patterns.into_iter().enumerate() {
            if to != old.patterns[pattern] {
                self.send(Command::SetPattern { pattern, to });
            }
        }
        for track in 0..TRACKS {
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

    fn choose_pattern(&mut self, pattern: usize) {
        if self.state.playing {
            self.chosen = pattern;
            self.send(Command::ChoosePattern(pattern));
            // The end of the bar may have been rendered since the last update.
            self.take_reports();
            self.state.queued = self.next_pattern();
        } else {
            self.show_pattern(pattern);
        }
    }

    /// Shows a pattern. While stopped, it is also the one to play next.
    fn show_pattern(&mut self, pattern: usize) {
        self.state.pattern = pattern;
        if !self.state.playing {
            self.chosen = pattern;
        }
        self.show_playheads();
    }

    /// Takes in which pattern is being heard.
    fn hear_pattern(&mut self, pattern: usize) {
        self.state.playing_pattern = Some(pattern);
        self.state.queued = self.next_pattern();
        if self.state.following {
            self.state.pattern = pattern;
        }
        self.show_playheads();
    }

    /// The pattern that is heard after the playing one, if another is coming. A
    /// switch that has been rendered can't be taken back, so the latest choice
    /// comes only after it.
    fn next_pattern(&self) -> Option<usize> {
        let playing = self.state.playing_pattern?;
        let rendered = self.coming_steps.iter().map(|coming| coming.step.pattern);
        let mut coming = rendered.chain([self.chosen]);
        coming.find(|&pattern| pattern != playing)
    }

    fn show_playheads(&mut self) {
        let shown = self.state.pattern;
        let heard = self.heard_step.filter(|heard| heard.step.pattern == shown);
        self.state.playheads = heard.map(|heard| heard.playheads);
    }

    /// Undoes or redoes an edit, making sure that the user can tell what
    /// changed.
    fn go_to(&mut self, project: Project) {
        let before = self.state.project.patterns;
        self.set_project(project);
        let after = &self.state.project.patterns;
        let mut changed: Vec<_> = (0..PATTERNS).filter(|&i| before[i] != after[i]).collect();
        // The grid can't both follow playback and go where the change is.
        let free = !self.state.playing || !self.state.following;
        if free
            && !changed.contains(&self.state.pattern)
            && let Some(&first) = changed.first()
        {
            self.show_pattern(first);
        }
        changed.retain(|&pattern| pattern != self.state.pattern);
        self.changed_unseen.append(&mut changed);
        self.changed_unseen.sort();
        self.changed_unseen.dedup();
    }

    fn edit_step(
        &mut self,
        pattern: usize,
        track: usize,
        step: usize,
        edit: impl FnOnce(&mut Step),
    ) {
        let to = &mut self.state.project.patterns[pattern].tracks[track].steps[step];
        edit(to);
        let to = *to;
        self.send(Command::SetStep {
            pattern,
            track,
            step,
            to,
        });
    }

    fn play_by_hand(&mut self, track: usize, velocity: u8) {
        assert!(track < TRACKS, "no track {track}");
        let recorded_in = self.state.playing_pattern.filter(|_| self.state.recording);
        let step = recorded_in.map(|playing| self.nearest_step(playing));
        self.send(Command::PlayVoice {
            track,
            velocity,
            instead_of: step,
        });
        if let Some(step) = step {
            self.record(track, step, velocity);
        }
    }

    /// Puts a hit on the grid, on the step that the track is on when `at` plays.
    fn record(&mut self, track: usize, at: RunStep, velocity: u8) {
        let step = at.on_track(&self.state.project.patterns[at.pattern].tracks[track]);
        self.edit_step(at.pattern, track, step, |step| {
            // One that was off gives back just what was played, whatever it was
            // set to when it was last on.
            let settings = if step.on { *step } else { Step::NEW };
            *step = Step {
                on: true,
                velocity,
                ..settings
            };
        });
    }

    /// The step whose start is nearest in time to what is being heard, which is
    /// the pattern `playing`.
    fn nearest_step(&self, playing: usize) -> RunStep {
        // Before the first step is heard, that is the only one near.
        let Some(latest) = self.heard_step else {
            return RunStep {
                number: 0,
                pattern: playing,
                pattern_start: 0,
            };
        };
        let next = self.coming_steps.front();
        let next_frame = next.map_or(self.next_frame, |step| step.frame);
        let since = self.heard.abs_diff(latest.frame);
        let until = self.heard.abs_diff(next_frame);
        match next {
            _ if since <= until => latest.step,
            Some(next) => next.step,
            None => self.step_after(latest.step),
        }
    }

    /// What the renderer will play after `step`, the latest that it has
    /// reported. It knows of every pattern chosen before that report was read.
    fn step_after(&self, step: RunStep) -> RunStep {
        let number = step.number + 1;
        if number.is_multiple_of(STEPS as u64) && self.chosen != step.pattern {
            return RunStep {
                number,
                pattern: self.chosen,
                pattern_start: number,
            };
        }
        RunStep { number, ..step }
    }

    /// Starts over with another project. All ways to do that come through here.
    fn replace_project(&mut self, project: Project) {
        self.state.recording = false;
        self.history.set_taking(false, &self.state.project);
        self.set_project(project);
        self.clear_history();
        self.saved = Some(self.state.project.clone());

        // The beat goes on, but with the new project's first pattern, whichever
        // one of the old project's was playing.
        self.project += 1;
        self.chosen = FIRST_PATTERN;
        for started in self.coming_steps.iter_mut().chain(&mut self.heard_step) {
            started.step.pattern = FIRST_PATTERN;
        }
        // Their steps were the old project's.
        self.heard_hits.clear();
        self.state.following = true;
        if self.state.playing {
            self.hear_pattern(FIRST_PATTERN);
        } else {
            self.show_pattern(FIRST_PATTERN);
        }
        self.changed_unseen.clear();
        self.send(Command::StartProject {
            project: self.project,
            pattern: FIRST_PATTERN,
        });
        self.send_batch();
    }

    fn forget_heard(&mut self) {
        self.heard_step = None;
        self.state.playheads = None;
        self.coming_steps.clear();
        self.heard_hits.clear();
    }

    /// Adds a command to those that [`Self::send_batch`] will send.
    fn send(&mut self, command: Command) {
        self.batch.push(command);
    }

    /// Sends everything that one action has led to. It reaches the renderer all
    /// at once, so that nothing is ever played half changed.
    fn send_batch(&mut self) {
        if !self.batch.is_empty() {
            assert!(self.batch.len() <= COMMANDS, "it would never fit");
            self.unsent.push_back(std::mem::take(&mut self.batch));
        }
        self.send_waiting();
    }

    fn send_waiting(&mut self) {
        while let Some(batch) = self.unsent.front() {
            if self.commands.push_entire_slice(batch).is_err() {
                return;
            }
            self.unsent.pop_front();
        }
    }
}
