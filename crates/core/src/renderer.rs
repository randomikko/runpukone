use rtrb::{Consumer, Producer};

use crate::effects::Effects;
use crate::kit::Kit;
use crate::messages::{Command, Hit, Report};
use crate::mixer::{Mixer, Silencing};
use crate::pattern::Step;
use crate::send_effects::SendEffects;
use crate::sequencer::Sequencer;
use crate::voices::Voices;
use crate::{CLOSED_HAT, DEFAULT_TEMPO, DEFAULT_VELOCITY, OPEN_HAT, TRACKS};

/// The audio callback's half of the core. Nothing here may allocate, lock or
/// touch files.
pub struct Renderer {
    sample_rate: f64,
    commands: Consumer<Command>,
    reports: Producer<Report>,
    sequencer: Sequencer,
    kit: Kit,
    silencing: Silencing,
    effects: Effects,
    voices: Voices,
    mixer: Mixer,
    send_effects: SendEffects,
    frame: u64,
    run: u64,
}

impl Renderer {
    pub(crate) fn new(
        sample_rate: f64,
        commands: Consumer<Command>,
        reports: Producer<Report>,
    ) -> Self {
        let effects = Effects::default();
        Self {
            sample_rate,
            commands,
            reports,
            sequencer: Sequencer::new(sample_rate),
            kit: Kit::default(),
            silencing: Silencing::default(),
            effects,
            voices: Voices::new(sample_rate, &Kit::default()),
            mixer: Mixer::new(sample_rate, &Kit::default(), &Silencing::default()),
            send_effects: SendEffects::new(sample_rate, &effects, DEFAULT_TEMPO),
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
        self.send_effects = SendEffects::new(sample_rate, &self.effects, self.sequencer.tempo());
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
            let returned = self.send_effects.next_frame(&tracks);
            *left = tracks.iter().map(|track| track[0]).sum::<f64>() + returned[0];
            *right = tracks.iter().map(|track| track[1]).sum::<f64>() + returned[1];
            self.frame += 1;
        }
    }

    /// Whether a voice or an effect still sounds. If not, the output stays
    /// silent until the next hit.
    pub fn is_ringing(&self) -> bool {
        (0..TRACKS).any(|track| self.voices.is_ringing(track)) || self.send_effects.is_ringing()
    }

    fn take_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            match command {
                Command::Play { run } => {
                    self.run = run;
                    self.sequencer.play(self.frame);
                }
                Command::Stop => self.sequencer.stop(),
                Command::SetTempo(bpm) => {
                    self.sequencer.set_tempo(bpm, self.frame);
                    self.send_effects.set_delay(&self.effects.delay, bpm);
                }
                Command::SetSwing(percent) => self.sequencer.set_swing(percent),
                Command::SetStep { track, step, to } => self.sequencer.set_step(track, step, to),
                Command::SetTrackLength { track, length } => {
                    self.sequencer.set_track_length(track, length)
                }
                Command::PlayVoice { track } => self.hit(track, None, DEFAULT_VELOCITY),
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

    fn update_mixer(&mut self) {
        self.mixer.set(&self.kit, &self.silencing, |track| {
            self.voices.is_ringing(track)
        });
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
        let hat_is_closed = self.sequencer.step(CLOSED_HAT, playheads[CLOSED_HAT]).on
            && self.silencing.is_audible(CLOSED_HAT);
        for (track, step) in playheads.into_iter().enumerate() {
            let Step { on, velocity } = self.sequencer.step(track, step);
            if on && !(track == OPEN_HAT && hat_is_closed) {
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
