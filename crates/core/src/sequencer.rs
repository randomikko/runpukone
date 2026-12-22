//! Decides when steps start and which hits they give. Knows nothing about
//! sound.

use crate::pattern::{Pattern, Step};
use crate::random::Random;
use crate::{DEFAULT_SWING, DEFAULT_TEMPO, TRACKS};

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
    pattern: Pattern,
    /// Where step 0 of this run falls, in fractional frames. All steps are
    /// placed from here, so rounding never accumulates.
    origin: f64,
    /// Counted from the start of the run, across bars. Each tick is passed
    /// exactly once, so no change of timing can lose or double a hit.
    next_tick: u64,
    /// What each track does in the step being played.
    turns: [Turn; TRACKS],
    random: Random,
    /// The number of the latest step that each track was told to be silent on.
    skipped: [Option<u64>; TRACKS],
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
            pattern: Pattern::EMPTY,
            origin: 0.0,
            next_tick: 0,
            turns: [Turn::default(); TRACKS],
            random: Random::new(seed),
            skipped: [None; TRACKS],
        }
    }

    pub fn play(&mut self, now: u64) {
        self.playing = true;
        self.origin = now as f64;
        self.next_tick = 0;
        self.skipped = [None; TRACKS];
    }

    pub fn stop(&mut self) {
        self.playing = false;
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

    pub fn set_step(&mut self, track: usize, step: usize, to: Step) {
        self.pattern.tracks[track].steps[step] = to;
    }

    pub fn set_track_length(&mut self, track: usize, length: usize) {
        self.pattern.tracks[track].length = length;
    }

    /// Makes a track silent on one step of this run, given by its number. Does
    /// nothing if that step has already started.
    pub fn skip(&mut self, track: usize, number: u64) {
        self.skipped[track] = self.skipped[track].max(Some(number));
    }

    fn is_skipped(&self, track: usize, number: u64) -> bool {
        self.skipped[track] == Some(number)
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// The frame at which the next step starts, or would if playing.
    pub fn next_step_frame(&self) -> u64 {
        self.tick_frame(self.next_tick.next_multiple_of(TICKS))
    }

    /// The frame at which the next tick falls, or would if playing.
    pub fn next_tick_frame(&self) -> u64 {
        self.tick_frame(self.next_tick)
    }

    /// Only for ticks of the step being played and the first one of the next.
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

    /// Moves to the next tick. If a step starts there, returns its number,
    /// counted from the start of the run, and which of its steps each track is
    /// on.
    ///
    /// That follows from the time since the start alone, so a track whose
    /// length is changed and changed back is where it would have been anyway.
    pub fn advance(&mut self) -> Option<(u64, [usize; TRACKS])> {
        let tick = self.next_tick;
        self.next_tick += 1;
        if !tick.is_multiple_of(TICKS) {
            return None;
        }
        let number = tick / TICKS;
        if number.is_multiple_of(2) {
            self.swing_now = self.swing;
        }
        for track in 0..TRACKS {
            self.turns[track] = self.turn(track, number);
        }
        Some((number, self.turns.map(|turn| turn.step)))
    }

    fn turn(&mut self, track: usize, number: u64) -> Turn {
        let pattern = &self.pattern.tracks[track];
        let step = (number % pattern.length as u64) as usize;
        let Step {
            on,
            probability,
            ratchet,
            ..
        } = pattern.steps[step];
        // A skipped step has been played by hand already, so it sounds whatever
        // its probability.
        let skipped = self.is_skipped(track, number);
        let sounding = on && (skipped || self.random.chance(probability));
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
        let pattern = &self.pattern.tracks[track];
        sounding && pattern.steps[step].on && step < pattern.length
    }

    /// The step and velocity of the hit that a track has on the latest tick, if
    /// any.
    pub fn hit(&self, track: usize) -> Option<(usize, u8)> {
        let Turn { step, hits, .. } = self.turns[track];
        let tick = (self.next_tick - 1) % TICKS;
        let due = hits > 0 && (tick * u64::from(hits)).is_multiple_of(TICKS);
        let velocity = self.pattern.tracks[track].steps[step].velocity;
        (due && self.is_sounding(track)).then_some((step, velocity))
    }

    /// The average length of a step, which swing doesn't change.
    fn step_frames(&self) -> f64 {
        self.sample_rate * 60.0 / self.tempo / 4.0
    }
}
