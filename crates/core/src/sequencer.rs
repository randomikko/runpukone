//! Decides when steps start. Knows nothing about sound.

use crate::{DEFAULT_TEMPO, STEPS, TRACKS};

pub(crate) struct Sequencer {
    sample_rate: f64,
    playing: bool,
    tempo: f64,
    steps: [[bool; STEPS]; TRACKS],
    /// Where step 0 of this run falls, in fractional frames. Step `n` starts
    /// at `origin + n * step_frames()`, so rounding never accumulates.
    origin: f64,
    next_step: u64,
}

impl Sequencer {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            playing: false,
            tempo: DEFAULT_TEMPO,
            steps: [[false; STEPS]; TRACKS],
            origin: 0.0,
            next_step: 0,
        }
    }

    pub fn play(&mut self, now: u64) {
        self.playing = true;
        self.origin = now as f64;
        self.next_step = 0;
    }

    pub fn stop(&mut self) {
        self.playing = false;
    }

    /// Changes tempo at `now`, keeping the position within the current step.
    pub fn set_tempo(&mut self, bpm: f64, now: u64) {
        self.keep_position(now, |sequencer| sequencer.tempo = bpm);
    }

    /// Changes sample rate at `now`, keeping the position within the current
    /// step.
    pub fn set_sample_rate(&mut self, sample_rate: f64, now: u64) {
        self.keep_position(now, |sequencer| sequencer.sample_rate = sample_rate);
    }

    /// Makes a change that alters the length of a step.
    fn keep_position(&mut self, now: u64, change: impl FnOnce(&mut Self)) {
        let steps_elapsed = (now as f64 - self.origin) / self.step_frames();
        change(self);
        self.origin = now as f64 - steps_elapsed * self.step_frames();
    }

    pub fn set_step(&mut self, track: usize, step: usize, on: bool) {
        self.steps[track][step] = on;
    }

    pub fn is_on(&self, track: usize, step: usize) -> bool {
        self.steps[track][step]
    }

    /// The frame at which the next step starts, if playing.
    pub fn next_step_frame(&self) -> Option<u64> {
        let start = self.origin + self.next_step as f64 * self.step_frames();
        self.playing.then_some(start.round() as u64)
    }

    /// Moves past the next step and returns its place in the bar.
    pub fn advance(&mut self) -> usize {
        let step = (self.next_step % STEPS as u64) as usize;
        self.next_step += 1;
        step
    }

    fn step_frames(&self) -> f64 {
        self.sample_rate * 60.0 / self.tempo / 4.0
    }
}
