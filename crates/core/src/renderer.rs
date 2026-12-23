use rtrb::{Consumer, Producer, RingBuffer};

use crate::effects::Effects;
use crate::kit::Kit;
use crate::master::Master;
use crate::messages::{Command, Hit, Report};
use crate::mixer::{Mixer, Silencing};
use crate::project::Project;
use crate::reports::Reports;
use crate::send_effects::SendEffects;
use crate::sequencer::Sequencer;
use crate::voices::Voices;
use crate::{CLOSED_HAT, OPEN_HAT, TRACKS};

/// The audio callback's half of the core. Nothing here may allocate, lock or
/// touch files.
pub struct Renderer {
    sample_rate: f64,
    commands: Consumer<Command>,
    reports: Reports,
    sequencer: Sequencer,
    kit: Kit,
    silencing: Silencing,
    effects: Effects,
    voices: Voices,
    mixer: Mixer,
    send_effects: SendEffects,
    master: Master,
    frame: u64,
    run: u64,
    project: u64,
    /// When the controller has been told that the next step will start.
    reported_next: Option<u64>,
}

impl Renderer {
    pub(crate) fn new(
        sample_rate: f64,
        seed: u64,
        commands: Consumer<Command>,
        reports: Producer<Report>,
    ) -> Self {
        Self::with_project(sample_rate, seed, Project::default(), commands, reports)
    }

    /// Renders a project without a controller. All settings are in place from
    /// the first frame on, instead of moving there.
    pub(crate) fn alone(sample_rate: f64, seed: u64, project: Project) -> Self {
        // Nobody sends commands or reads the reports.
        let (_, commands) = RingBuffer::new(1);
        let (reports, _) = RingBuffer::new(1);
        Self::with_project(sample_rate, seed, project, commands, reports)
    }

    fn with_project(
        sample_rate: f64,
        seed: u64,
        project: Project,
        commands: Consumer<Command>,
        reports: Producer<Report>,
    ) -> Self {
        // Taken apart so that a new field can't be forgotten here.
        let Project {
            tempo,
            swing,
            patterns,
            kit,
            silencing,
            effects,
        } = project;
        let mut sequencer = Sequencer::new(sample_rate, seed);
        sequencer.set_tempo(tempo, 0);
        sequencer.set_swing(swing);
        for (pattern, to) in patterns.into_iter().enumerate() {
            sequencer.set_pattern(pattern, to);
        }
        Self {
            sample_rate,
            commands,
            reports: Reports::new(reports),
            sequencer,
            voices: Voices::new(sample_rate, &kit),
            mixer: Mixer::new(sample_rate, &kit, &silencing),
            kit,
            silencing,
            effects,
            send_effects: SendEffects::new(sample_rate, &effects, tempo),
            master: Master::new(sample_rate, &effects),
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
        self.send_effects = SendEffects::new(sample_rate, &self.effects, self.sequencer.tempo());
        self.master = Master::new(sample_rate, &self.effects);
    }

    /// Fills both channels with the next frames of audio.
    pub fn render(&mut self, left: &mut [f64], right: &mut [f64]) {
        self.reports.send_waiting();
        self.take_commands();
        self.report_next_step();
        for (left, right) in left.iter_mut().zip(right) {
            let tracks = self.next_tracks();
            [*left, *right] = self.mix(&tracks);
        }
    }

    /// The next frame of each track, after level and pan.
    pub(crate) fn next_tracks(&mut self) -> [[f64; 2]; TRACKS] {
        while self.sequencer.is_playing() && self.sequencer.next_tick_frame() <= self.frame {
            self.advance();
        }
        self.frame += 1;
        self.mixer.next_frame(self.voices.next_samples())
    }

    /// Takes a frame of each track through the effects to the final output.
    pub(crate) fn mix(&mut self, tracks: &[[f64; 2]; TRACKS]) -> [f64; 2] {
        let returned = self.send_effects.next_frame(tracks);
        let mix = [0, 1].map(|side| {
            let tracks = tracks.iter().map(|track| track[side]);
            tracks.sum::<f64>() + returned[side]
        });
        self.master.next_frame(mix)
    }

    /// Plays a pattern from its start.
    pub(crate) fn play(&mut self, pattern: usize) {
        self.sequencer.play(pattern, self.frame);
    }

    pub(crate) fn stop(&mut self) {
        self.sequencer.stop();
    }

    /// The frame at which this many bars have been played, if that is asked
    /// before the first one.
    pub(crate) fn end_of_bar(&self, bars: u32) -> u64 {
        self.sequencer.bar_frame(bars)
    }

    /// Whether a track's voice still sounds.
    pub(crate) fn is_track_ringing(&self, track: usize) -> bool {
        self.voices.is_ringing(track)
    }

    pub(crate) fn are_effects_ringing(&self) -> bool {
        self.send_effects.is_ringing()
    }

    /// Whether a voice, the reverb or the delay still sounds. If not, nothing
    /// enters the master until the next hit. Drive's filters may take a few
    /// milliseconds more to settle.
    pub fn is_ringing(&self) -> bool {
        (0..TRACKS).any(|track| self.is_track_ringing(track)) || self.are_effects_ringing()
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
                Command::SetTempo(bpm) => {
                    self.sequencer.set_tempo(bpm, self.frame);
                    self.send_effects.set_delay(&self.effects.delay, bpm);
                }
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
                Command::SetDrive(drive) => {
                    self.effects.drive = drive;
                    self.master.set(&self.effects);
                }
                Command::PlayVoice {
                    track,
                    velocity,
                    instead_of,
                } => {
                    if let Some(step) = instead_of {
                        self.sequencer.skip(track, step);
                    }
                    let recorded_on = instead_of
                        .map(|step| (step.pattern, self.sequencer.step_on_track(track, step)));
                    self.hit(track, None, velocity, recorded_on);
                }
                Command::SetKnob { track, knob, value } => {
                    self.kit.set(track, knob, value);
                    self.voices.set(track, self.kit.sound(track));
                    self.update_mixer();
                }
                Command::SetSound { track, to } => {
                    self.voices.set(track, &to);
                    self.kit.set_sound(track, to);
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
                Command::SetSends { track, sends } => {
                    self.effects.sends[track] = sends;
                    let ringing = self.voices.is_ringing(track);
                    self.send_effects.set_sends(track, &sends, ringing);
                }
                Command::SetReverb(reverb) => {
                    self.effects.reverb = reverb;
                    self.send_effects.set_reverb(&reverb);
                }
                Command::SetDelay(delay) => {
                    self.effects.delay = delay;
                    self.send_effects.set_delay(&delay, self.sequencer.tempo());
                }
            }
        }
    }

    /// Tells the controller if the next step has moved.
    fn report_next_step(&mut self) {
        let next_frame = self.sequencer.next_step_frame();
        if self.sequencer.is_playing() && self.reported_next != Some(next_frame) {
            let run = self.run;
            self.reports.send(Report::NextStepMoved { run, next_frame });
            self.reported_next = Some(next_frame);
        }
    }

    fn update_mixer(&mut self) {
        self.mixer.set(&self.kit, &self.silencing, |track| {
            self.voices.is_ringing(track)
        });
    }

    fn advance(&mut self) {
        if let Some((step, playheads)) = self.sequencer.advance() {
            let next_frame = self.sequencer.next_step_frame();
            self.reports.send(Report::StepStarted {
                run: self.run,
                project: self.project,
                step,
                frame: self.frame,
                next_frame,
                playheads,
            });
            self.reported_next = Some(next_frame);
        }
        // Asked again for every hit of a ratchet, so that the two never sound
        // together, whatever is changed or muted in the middle of one.
        let hat_is_closed =
            self.sequencer.is_sounding(CLOSED_HAT) && self.silencing.is_audible(CLOSED_HAT);
        for track in 0..TRACKS {
            let replaced = track == OPEN_HAT && hat_is_closed;
            if let Some((step, velocity)) = self.sequencer.hit(track)
                && !replaced
            {
                let place = (self.sequencer.pattern(), step);
                self.hit(track, Some(step), velocity, Some(place));
            }
        }
    }

    /// Strikes a voice. `place` is the pattern and the step that the hit belongs
    /// to, whether it comes from there or is being recorded there.
    fn hit(
        &mut self,
        track: usize,
        step: Option<usize>,
        velocity: u8,
        place: Option<(usize, usize)>,
    ) {
        let audible = self.silencing.is_audible(track);
        // A closed hi-hat that nobody hears shouldn't be noticed in the open one.
        if track == CLOSED_HAT && audible {
            self.voices.cut_off(OPEN_HAT);
        }
        self.voices.strike(track, velocity);
        self.reports.send(Report::Hit {
            hit: Hit {
                frame: self.frame,
                track,
                step,
                velocity,
            },
            run: self.run,
            project: self.project,
            heard_on: place.filter(|_| audible),
        });
    }
}
