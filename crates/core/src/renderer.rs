use rtrb::{Consumer, Producer};

use crate::TRACKS;
use crate::kick::Kick;
use crate::messages::{Command, Hit, Report};
use crate::sequencer::Sequencer;

/// The audio callback's half of the core. Nothing here may allocate, lock or
/// touch files.
pub struct Renderer {
    sample_rate: f64,
    commands: Consumer<Command>,
    reports: Producer<Report>,
    sequencer: Sequencer,
    kick: Kick,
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
            kick: Kick::new(sample_rate),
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
        self.kick = Kick::new(sample_rate);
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
            let sample = self.kick.next_sample();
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
                Command::SetStep { track, step, on } => self.sequencer.set_step(track, step, on),
            }
        }
    }

    fn start_step(&mut self) {
        let step = self.sequencer.advance();
        // A full queue only means that the interface has stopped looking, so
        // reports that don't fit can be dropped.
        let _ = self.reports.push(Report::StepStarted {
            run: self.run,
            frame: self.frame,
            step,
        });
        for track in 0..TRACKS {
            if self.sequencer.is_on(track, step) {
                self.kick.strike();
                let _ = self.reports.push(Report::Hit(Hit {
                    frame: self.frame,
                    track,
                    step,
                }));
            }
        }
    }
}
