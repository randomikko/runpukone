use rtrb::{Consumer, Producer};

use crate::messages::{Command, Hit, Report};
use crate::pattern::Step;
use crate::sequencer::Sequencer;
use crate::voices::Voices;
use crate::{CLOSED_HAT, DEFAULT_VELOCITY, OPEN_HAT};

/// The audio callback's half of the core. Nothing here may allocate, lock or
/// touch files.
pub struct Renderer {
    sample_rate: f64,
    commands: Consumer<Command>,
    reports: Producer<Report>,
    sequencer: Sequencer,
    voices: Voices,
    frame: u64,
    run: u64,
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
            voices: Voices::new(sample_rate),
            frame: 0,
            run: 0,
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
        self.voices = Voices::new(sample_rate);
    }

    /// Fills both channels with the next frames of audio.
    pub fn render(&mut self, left: &mut [f64], right: &mut [f64]) {
        self.take_commands();
        for (left, right) in left.iter_mut().zip(right) {
            while self
                .sequencer
                .next_step_frame()
                .is_some_and(|start| start <= self.frame)
            {
                self.start_step();
            }
            let sample = self.voices.next_sample();
            *left = sample;
            *right = sample;
            self.frame += 1;
        }
    }

    fn take_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            match command {
                Command::Play { run } => {
                    self.run = run;
                    self.sequencer.play(self.frame);
                }
                Command::Stop => self.sequencer.stop(),
                Command::SetTempo(bpm) => self.sequencer.set_tempo(bpm, self.frame),
                Command::SetSwing(percent) => self.sequencer.set_swing(percent),
                Command::SetStep { track, step, to } => self.sequencer.set_step(track, step, to),
                Command::SetTrackLength { track, length } => {
                    self.sequencer.set_track_length(track, length)
                }
                Command::PlayVoice { track } => self.hit(track, None, DEFAULT_VELOCITY),
            }
        }
    }

    fn start_step(&mut self) {
        let playheads = self.sequencer.advance();
        // A full queue only means that the interface has stopped looking, so
        // reports that don't fit can be dropped.
        let _ = self.reports.push(Report::StepStarted {
            run: self.run,
            frame: self.frame,
            playheads,
        });
        let hat_is_closed = self.sequencer.step(CLOSED_HAT, playheads[CLOSED_HAT]).on;
        for (track, step) in playheads.into_iter().enumerate() {
            let Step { on, velocity } = self.sequencer.step(track, step);
            if on && !(track == OPEN_HAT && hat_is_closed) {
                self.hit(track, Some(step), velocity);
            }
        }
    }

    fn hit(&mut self, track: usize, step: Option<usize>, velocity: u8) {
        self.voices.strike(track, velocity);
        let _ = self.reports.push(Report::Hit(Hit {
            frame: self.frame,
            track,
            step,
            velocity,
        }));
    }
}
