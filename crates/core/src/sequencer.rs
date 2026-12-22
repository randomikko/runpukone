//! Decides when steps start. Knows nothing about sound.

use crate::messages::RunStep;
use crate::pattern::{Pattern, Step};
use crate::{DEFAULT_SWING, DEFAULT_TEMPO, PATTERNS, STEPS, TRACKS};

pub(crate) struct Sequencer {
    sample_rate: f64,
    playing: bool,
    tempo: f64,
    swing: f64,
    /// The swing of the two steps being played. Changes wait for the next two,
    /// so that a step never falls between its old place and its new one.
    swing_now: f64,
    patterns: [Pattern; PATTERNS],
    /// The pattern being played.
    pattern: usize,
    /// The number of the step on which it started.
    pattern_start: u64,
    /// The pattern to play from the next bar on.
    chosen: usize,
    /// Where step 0 of this run falls, in fractional frames. All steps are
    /// placed from here, so rounding never accumulates.
    origin: f64,
    /// Counted from the start of the run, across bars.
    next_step: u64,
    /// The latest step that each track was told to be silent on.
    skipped: [Option<RunStep>; TRACKS],
}

impl Sequencer {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            playing: false,
            tempo: DEFAULT_TEMPO,
            swing: DEFAULT_SWING,
            swing_now: DEFAULT_SWING,
            patterns: [Pattern::EMPTY; PATTERNS],
            pattern: 0,
            pattern_start: 0,
            chosen: 0,
            origin: 0.0,
            next_step: 0,
            skipped: [None; TRACKS],
        }
    }

    pub fn play(&mut self, pattern: usize, now: u64) {
        self.playing = true;
        self.pattern = pattern;
        self.pattern_start = 0;
        self.chosen = pattern;
        self.origin = now as f64;
        self.next_step = 0;
        self.skipped = [None; TRACKS];
    }

    pub fn stop(&mut self) {
        self.playing = false;
    }

    /// Changes to another pattern at the end of the bar.
    pub fn choose_pattern(&mut self, pattern: usize) {
        self.chosen = pattern;
    }

    /// Changes to another pattern at once, keeping the place in the bar.
    pub fn go_to_pattern(&mut self, pattern: usize) {
        self.pattern = pattern;
        self.chosen = pattern;
        self.skipped = [None; TRACKS];
    }

    /// Changes tempo at `now`, keeping the position within the current step.
    pub fn set_tempo(&mut self, bpm: f64, now: u64) {
        self.keep_position(now, |sequencer| sequencer.tempo = bpm);
    }

    /// Changes swing, starting from the next step that swing doesn't move.
    pub fn set_swing(&mut self, percent: f64) {
        self.swing = percent;
    }

    /// Changes sample rate at `now`, keeping the position within the current
    /// step.
    pub fn set_sample_rate(&mut self, sample_rate: f64, now: u64) {
        self.keep_position(now, |sequencer| sequencer.sample_rate = sample_rate);
    }

    /// Makes a change that stretches or squeezes time. All steps move in
    /// proportion, swung or not, so the place in the beat can be measured in
    /// steps of average length.
    fn keep_position(&mut self, now: u64, change: impl FnOnce(&mut Self)) {
        let steps_elapsed = (now as f64 - self.origin) / self.step_frames();
        change(self);
        self.origin = now as f64 - steps_elapsed * self.step_frames();
    }

    pub fn set_pattern(&mut self, pattern: usize, to: Pattern) {
        self.patterns[pattern] = to;
    }

    pub fn set_step(&mut self, pattern: usize, track: usize, step: usize, to: Step) {
        self.patterns[pattern].tracks[track].steps[step] = to;
    }

    pub fn set_track_length(&mut self, pattern: usize, track: usize, length: usize) {
        self.patterns[pattern].tracks[track].length = length;
    }

    /// Makes a track silent on one step of this run. Does nothing if that step
    /// has already started, or if another pattern is playing by then.
    pub fn skip(&mut self, track: usize, step: RunStep) {
        if self.skipped[track].is_none_or(|latest| latest.number <= step.number) {
            self.skipped[track] = Some(step);
        }
    }

    pub fn is_skipped(&self, track: usize, step: RunStep) -> bool {
        self.skipped[track] == Some(step)
    }

    /// A step of the pattern being played.
    pub fn step(&self, track: usize, step: usize) -> Step {
        self.patterns[self.pattern].tracks[track].steps[step]
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// The frame at which the next step starts, or would if playing.
    pub fn next_step_frame(&self) -> u64 {
        let swung = !self.next_step.is_multiple_of(2);
        let steps = if swung {
            (self.next_step - 1) as f64 + self.swing_now / 50.0
        } else {
            self.next_step as f64
        };
        let start = self.origin + steps * self.step_frames();
        start.round() as u64
    }

    /// Moves past the next step and returns it. A bar line is where the pattern
    /// changes, if another has been chosen.
    pub fn advance(&mut self) -> RunStep {
        let number = self.next_step;
        self.next_step += 1;
        if number.is_multiple_of(2) {
            self.swing_now = self.swing;
        }
        if number.is_multiple_of(STEPS as u64) && self.chosen != self.pattern {
            self.pattern = self.chosen;
            self.pattern_start = number;
        }
        RunStep {
            number,
            pattern: self.pattern,
            pattern_start: self.pattern_start,
        }
    }

    /// Which of its steps each track is on.
    pub fn playheads(&self, step: RunStep) -> [usize; TRACKS] {
        let tracks = &self.patterns[step.pattern].tracks;
        std::array::from_fn(|track| step.on_track(&tracks[track]))
    }

    /// The average length of a step, which swing doesn't change.
    fn step_frames(&self) -> f64 {
        self.sample_rate * 60.0 / self.tempo / 4.0
    }
}
