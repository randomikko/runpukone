//! Decides when steps start and which hits they give. Knows nothing about
//! sound.

use crate::messages::RunStep;
use crate::pattern::{Pattern, Step};
use crate::random::Random;
use crate::{DEFAULT_SWING, DEFAULT_TEMPO, PATTERNS, STEPS, TRACKS};

/// Every step, however long, is divided evenly into this many ticks. It is a
/// multiple of every ratchet, so all hits fall on a tick.
const TICKS: u64 = 12;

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
    /// Counted from the start of the run, across bars. Each tick is passed
    /// exactly once, so no change of timing can lose or double a hit.
    next_tick: u64,
    /// What each track does in the step being played.
    turns: [Turn; TRACKS],
    random: Random,
    /// The latest step that each track was told to be silent on.
    skipped: [Option<RunStep>; TRACKS],
}

/// What a track does in one step, settled when the step starts so that its hits
/// stay evenly spaced.
#[derive(Clone, Copy, Default)]
struct Turn {
    /// The track's own step, counted from 0.
    step: usize,
    /// Whether the step sounds this time, from the pattern or by hand.
    sounding: bool,
    /// How many hits the pattern gives it.
    hits: u8,
}

impl Sequencer {
    pub fn new(sample_rate: f64, seed: u64) -> Self {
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
            next_tick: 0,
            turns: [Turn::default(); TRACKS],
            random: Random::new(seed),
            skipped: [None; TRACKS],
        }
    }

    pub fn play(&mut self, pattern: usize, now: u64) {
        self.playing = true;
        self.pattern = pattern;
        self.pattern_start = 0;
        self.chosen = pattern;
        self.origin = now as f64;
        self.next_tick = 0;
        self.skipped = [None; TRACKS];
    }

    pub fn stop(&mut self) {
        self.playing = false;
    }

    /// Changes to another pattern at the end of the bar.
    pub fn choose_pattern(&mut self, pattern: usize) {
        self.chosen = pattern;
    }

    /// Changes to another pattern at once, keeping the place in the bar. The
    /// step being played has no more hits, because they were the old pattern's.
    pub fn go_to_pattern(&mut self, pattern: usize) {
        self.pattern = pattern;
        self.chosen = pattern;
        self.skipped = [None; TRACKS];
        self.turns = [Turn::default(); TRACKS];
    }

    /// Changes tempo at `now`, keeping the position within the current step.
    pub fn set_tempo(&mut self, bpm: f64, now: u64) {
        self.keep_position(now, |sequencer| sequencer.tempo = bpm);
    }

    pub fn tempo(&self) -> f64 {
        self.tempo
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

    /// Makes a track silent on one step of this run, because a hit is being
    /// recorded there. It is too late if that step has already started, and
    /// nothing is left out if another pattern is playing by then.
    pub fn skip(&mut self, track: usize, step: RunStep) {
        let on_track = self.step_on_track(track, step);
        let is_off = !self.patterns[step.pattern].tracks[track].steps[on_track].on;
        if is_off && (self.pattern, self.turns[track].step) == (step.pattern, on_track) {
            // It is about to be turned on with a single hit. If it was turned off
            // while it was playing, the rest of its old ratchet must not come back.
            self.turns[track].hits = 0;
        }
        if self.skipped[track].is_none_or(|latest| latest.number <= step.number) {
            self.skipped[track] = Some(step);
        }
    }

    fn is_skipped(&self, track: usize, step: RunStep) -> bool {
        self.skipped[track] == Some(step)
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// The pattern being played.
    pub fn pattern(&self) -> usize {
        self.pattern
    }

    /// Which of its steps a track is on when `at` plays.
    pub fn step_on_track(&self, track: usize, at: RunStep) -> usize {
        at.on_track(&self.patterns[at.pattern].tracks[track])
    }

    /// The frame at which the next step starts, or would if playing.
    pub fn next_step_frame(&self) -> u64 {
        self.tick_frame(self.next_tick.next_multiple_of(TICKS))
    }

    /// The frame at which the next tick falls, or would if playing.
    pub fn next_tick_frame(&self) -> u64 {
        self.tick_frame(self.next_tick)
    }

    /// The frame at which a bar starts, counted from 0. Swing doesn't move it.
    pub fn bar_frame(&self, bar: u32) -> u64 {
        self.tick_frame(u64::from(bar) * STEPS as u64 * TICKS)
    }

    /// Only for the first ticks of bars, ticks of the step being played and the first one of the next.
    fn tick_frame(&self, tick: u64) -> u64 {
        let step = tick / TICKS;
        let first = self.swing_now / 50.0;
        let (start, length) = if step.is_multiple_of(2) {
            (step as f64, first)
        } else {
            ((step - 1) as f64 + first, 2.0 - first)
        };
        let steps = start + length * (tick % TICKS) as f64 / TICKS as f64;
        (self.origin + steps * self.step_frames()).round() as u64
    }

    /// Moves to the next tick. If a step starts there, returns it and which of
    /// its steps each track is on.
    ///
    /// The first step of a bar is where the pattern changes, if another has been
    /// chosen, but not at the start of the run, where no bar has ended. All that
    /// the old one had left to play has been played by then.
    pub fn advance(&mut self) -> Option<(RunStep, [usize; TRACKS])> {
        let tick = self.next_tick;
        self.next_tick += 1;
        if !tick.is_multiple_of(TICKS) {
            return None;
        }
        let number = tick / TICKS;
        if number.is_multiple_of(2) {
            self.swing_now = self.swing;
        }
        let bar_ended = number > 0 && number.is_multiple_of(STEPS as u64);
        if bar_ended && self.chosen != self.pattern {
            self.pattern = self.chosen;
            self.pattern_start = number;
        }
        let step = RunStep {
            number,
            pattern: self.pattern,
            pattern_start: self.pattern_start,
        };
        for track in 0..TRACKS {
            self.turns[track] = self.turn(track, step);
        }
        Some((step, self.turns.map(|turn| turn.step)))
    }

    fn turn(&mut self, track: usize, at: RunStep) -> Turn {
        let pattern = &self.patterns[at.pattern].tracks[track];
        let step = at.on_track(pattern);
        let Step {
            on,
            probability,
            ratchet,
            ..
        } = pattern.steps[step];
        // A skipped step has been played by hand already, so it sounds whatever
        // its probability.
        let skipped = self.is_skipped(track, at);
        let sounding = on && (skipped || self.random.happens(probability));
        let hits = if sounding && !skipped { ratchet } else { 0 };
        Turn {
            step,
            sounding,
            hits,
        }
    }

    /// Whether a track sounds in the step being played. No longer if the step
    /// has been turned off or left outside the track since it started.
    pub fn is_sounding(&self, track: usize) -> bool {
        let Turn { step, sounding, .. } = self.turns[track];
        let pattern = &self.patterns[self.pattern].tracks[track];
        sounding && pattern.steps[step].on && step < pattern.length
    }

    /// The step and velocity of the hit that a track has on the latest tick, if
    /// any.
    pub fn hit(&self, track: usize) -> Option<(usize, u8)> {
        let Turn { step, hits, .. } = self.turns[track];
        let tick = (self.next_tick - 1) % TICKS;
        let due = hits > 0 && (tick * u64::from(hits)).is_multiple_of(TICKS);
        let velocity = self.patterns[self.pattern].tracks[track].steps[step].velocity;
        (due && self.is_sounding(track)).then_some((step, velocity))
    }

    /// The average length of a step, which swing doesn't change.
    fn step_frames(&self) -> f64 {
        self.sample_rate * 60.0 / self.tempo / 4.0
    }
}
