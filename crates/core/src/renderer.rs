use rtrb::{Consumer, Producer};

use crate::kit::Kit;
use crate::messages::{Command, Hit, Report};
use crate::mixer::{Mixer, Silencing};
use crate::sequencer::Sequencer;
use crate::voices::Voices;
use crate::{CLOSED_HAT, OPEN_HAT, TRACKS};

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
        for (left, right) in left.iter_mut().zip(right) {
            while self
                .sequencer
                .next_step_frame()
                .is_some_and(|start| start <= self.frame)
            {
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
                Command::Play { run } => {
                    self.run = run;
                    self.sequencer.play(self.frame);
                }
                Command::Stop => self.sequencer.stop(),
                Command::SetTempo(bpm) => self.sequencer.set_tempo(bpm, self.frame),
                Command::SetStep { track, step, on } => self.sequencer.set_step(track, step, on),
                Command::PlayVoice { track } => self.hit(track, None),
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

    fn update_mixer(&mut self) {
        self.mixer.set(&self.kit, &self.silencing, |track| {
            self.voices.is_ringing(track)
        });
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
        let hat_is_closed =
            self.sequencer.is_on(CLOSED_HAT, step) && self.silencing.is_audible(CLOSED_HAT);
        for track in 0..TRACKS {
            if self.sequencer.is_on(track, step) && !(track == OPEN_HAT && hat_is_closed) {
                self.hit(track, Some(step));
            }
        }
    }

    fn hit(&mut self, track: usize, step: Option<usize>) {
        // A closed hi-hat that nobody hears shouldn't be noticed in the open one.
        if track == CLOSED_HAT && self.silencing.is_audible(CLOSED_HAT) {
            self.voices.cut_off(OPEN_HAT);
        }
        self.voices.strike(track);
        let _ = self.reports.push(Report::Hit(Hit {
            frame: self.frame,
            track,
            step,
        }));
    }
}
