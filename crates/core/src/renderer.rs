use rtrb::{Consumer, Producer};

use crate::kit::Kit;
use crate::messages::{Command, Hit, Report};
use crate::mixer::{Mixer, Silencing};
use crate::pattern::Step;
use crate::sequencer::Sequencer;
use crate::voices::Voices;
use crate::{CLOSED_HAT, OPEN_HAT};

/// The audio callback's half of the core. Nothing here may allocate, lock or
/// touch files.
pub struct Renderer {
    sample_rate: f64,
    commands: Consumer<Command>,
    reports: Producer<Report>,
    sequencer: Sequencer,
    kit: Kit,
    silencing: Silencing,
    voices: Voices,
    mixer: Mixer,
    frame: u64,
    run: u64,
    project: u64,
    /// When the controller believes that the next step will start.
    reported_next: Option<u64>,
}

impl Renderer {
    pub(crate) fn new(
        sample_rate: f64,
        commands: Consumer<Command>,
        reports: Producer<Report>,
    ) -> Self {
        Self {
            sample_rate,
            commands,
            reports,
            sequencer: Sequencer::new(sample_rate),
            kit: Kit::default(),
            silencing: Silencing::default(),
            voices: Voices::new(sample_rate, &Kit::default()),
            mixer: Mixer::new(sample_rate, &Kit::default(), &Silencing::default()),
            frame: 0,
            run: 0,
            project: 0,
            reported_next: None,
        }
    }

    /// Moves to an output that may have another sample rate, keeping the place
    /// in the beat. If the rate does change, sounds still ringing are cut off.
    /// Meant to be called between streams, not from the audio callback.
    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        if sample_rate == self.sample_rate {
            return;
        }
        self.sample_rate = sample_rate;
        self.sequencer.set_sample_rate(sample_rate, self.frame);
        self.voices = Voices::new(sample_rate, &self.kit);
        self.mixer = Mixer::new(sample_rate, &self.kit, &self.silencing);
    }

    /// Fills both channels with the next frames of audio.
    pub fn render(&mut self, left: &mut [f64], right: &mut [f64]) {
        self.take_commands();
        self.report_next_step();
        for (left, right) in left.iter_mut().zip(right) {
            while self.sequencer.is_playing() && self.sequencer.next_step_frame() <= self.frame {
                self.start_step();
            }
            let tracks = self.mixer.next_frame(self.voices.next_samples());
            *left = tracks.iter().map(|track| track[0]).sum();
            *right = tracks.iter().map(|track| track[1]).sum();
            self.frame += 1;
        }
    }

    fn take_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            match command {
                Command::Play { run, pattern } => {
                    self.run = run;
                    self.sequencer.play(pattern, self.frame);
                }
                Command::Stop => self.sequencer.stop(),
                Command::ChoosePattern(pattern) => self.sequencer.choose_pattern(pattern),
                Command::StartProject { project, pattern } => {
                    self.project = project;
                    self.sequencer.go_to_pattern(pattern);
                }
                Command::SetTempo(bpm) => self.sequencer.set_tempo(bpm, self.frame),
                Command::SetSwing(percent) => self.sequencer.set_swing(percent),
                Command::SetStep {
                    pattern,
                    track,
                    step,
                    to,
                } => self.sequencer.set_step(pattern, track, step, to),
                Command::SetPattern { pattern, to } => self.sequencer.set_pattern(pattern, to),
                Command::SetTrackLength {
                    pattern,
                    track,
                    length,
                } => self.sequencer.set_track_length(pattern, track, length),
                Command::PlayVoice {
                    track,
                    velocity,
                    instead_of,
                } => {
                    if let Some(step) = instead_of {
                        self.sequencer.skip(track, step);
                    }
                    self.hit(track, None, velocity);
                }
                Command::SetKnob { track, knob, value } => {
                    self.kit.set(track, knob, value);
                    self.voices.set_knobs(track, self.kit.voice(track));
                    self.update_mixer();
                }
                Command::SetMute { track, on } => {
                    self.silencing.muted[track] = on;
                    self.update_mixer();
                }
                Command::SetSolo { track, on } => {
                    self.silencing.soloed[track] = on;
                    self.update_mixer();
                }
            }
        }
    }

    /// Tells the controller if the next step has moved.
    fn report_next_step(&mut self) {
        let next_frame = self.sequencer.next_step_frame();
        if self.sequencer.is_playing() && self.reported_next != Some(next_frame) {
            let run = self.run;
            let moved = Report::NextStepMoved { run, next_frame };
            if self.reports.push(moved).is_ok() {
                self.reported_next = Some(next_frame);
            }
        }
    }

    fn update_mixer(&mut self) {
        self.mixer.set(&self.kit, &self.silencing, |track| {
            self.voices.is_ringing(track)
        });
    }

    fn start_step(&mut self) {
        let run_step = self.sequencer.advance();
        let playheads = self.sequencer.playheads(run_step);
        let next_frame = self.sequencer.next_step_frame();
        // A full queue only means that the interface has stopped looking, so
        // reports that don't fit can be dropped.
        let _ = self.reports.push(Report::StepStarted {
            run: self.run,
            project: self.project,
            step: run_step,
            frame: self.frame,
            next_frame,
            playheads,
        });
        self.reported_next = Some(next_frame);
        let hat_is_closed = self.sequencer.step(CLOSED_HAT, playheads[CLOSED_HAT]).on
            && self.silencing.is_audible(CLOSED_HAT);
        for (track, step) in playheads.into_iter().enumerate() {
            let Step { on, velocity } = self.sequencer.step(track, step);
            let replaced = track == OPEN_HAT && hat_is_closed;
            if on && !replaced && !self.sequencer.is_skipped(track, run_step) {
                self.hit(track, Some(step), velocity);
            }
        }
    }

    fn hit(&mut self, track: usize, step: Option<usize>, velocity: u8) {
        // A closed hi-hat that nobody hears shouldn't be noticed in the open one.
        if track == CLOSED_HAT && self.silencing.is_audible(CLOSED_HAT) {
            self.voices.cut_off(OPEN_HAT);
        }
        self.voices.strike(track, velocity);
        let _ = self.reports.push(Report::Hit(Hit {
            frame: self.frame,
            track,
            step,
            velocity,
        }));
    }
}
