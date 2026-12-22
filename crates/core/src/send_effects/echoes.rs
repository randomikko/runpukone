//! A delay whose echoes stay in time with the beat.

use super::{Smoother, around, or_silence};
use crate::TEMPO_RANGE;
use crate::effects::{Delay, NoteLength};
use crate::glide::Glide;

/// How long it takes to move to another delay time. Shorter than the shortest
/// one, which is a sixteenth at 400 BPM: 37.5 ms.
const FADE_SECONDS: f64 = 0.03;
/// Echoes lose what is below this, or kicks would turn them to mud.
const LOW_CUT_HZ: f64 = 120.0;

pub(super) struct Echoes {
    sample_rate: f64,
    /// All that has gone in lately, echoes included, as left and right. The
    /// oldest is at `at`, and is replaced next. It holds a half note at the
    /// slowest tempo, which is 12 seconds: 9 MB at 48 kHz.
    line: Box<[[f64; 2]]>,
    at: usize,
    /// The delay to have, in frames. `tap` moves to it when it can.
    delay: usize,
    tap: Tap,
    /// The tap being faded out, and the frames until it is gone.
    old_tap: Option<(Tap, usize)>,
    fade: usize,
    /// The feedback, and the pace of `highs`.
    sound: Glide<2>,
    highs: [Smoother; 2],
    lows: [Smoother; 2],
    low_cut: f64,
    /// Frames since something other than silence went in. Once that is longer
    /// than the delay, there is nothing left to hear.
    quiet: usize,
    ringing: bool,
}

/// A place in the line where echoes are read. To change the delay, one tap
/// fades out as another fades in somewhere else. Sliding a single one along
/// would bend the pitch of the echoes.
#[derive(Clone, Copy)]
struct Tap {
    /// How many frames behind the input it is.
    delay: usize,
    /// How far it is past the part of the line that isn't to be heard: what
    /// was there before the last silence, or has already had its echo.
    past: i64,
}

impl Echoes {
    pub fn new(sample_rate: f64, settings: &Delay, tempo: f64) -> Self {
        let longest = frames(NoteLength::Half, *TEMPO_RANGE.start(), sample_rate);
        let delay = frames(settings.time, tempo, sample_rate);
        Self {
            sample_rate,
            line: vec![[0.0; 2]; longest].into(),
            at: 0,
            delay,
            tap: Tap { delay, past: 0 },
            old_tap: None,
            fade: (FADE_SECONDS * sample_rate) as usize,
            sound: Glide::new(sound(settings, sample_rate), sample_rate),
            highs: Default::default(),
            lows: Default::default(),
            low_cut: Smoother::pace(LOW_CUT_HZ, sample_rate),
            quiet: 0,
            ringing: false,
        }
    }

    pub fn set(&mut self, settings: &Delay, tempo: f64) {
        self.delay = frames(settings.time, tempo, self.sample_rate);
        let sound = sound(settings, self.sample_rate);
        if self.ringing {
            self.sound.go_to(sound);
        } else {
            self.sound.jump_to(sound);
        }
    }

    pub fn is_ringing(&self) -> bool {
        self.ringing
    }

    pub fn next(&mut self, input: [f64; 2]) -> [f64; 2] {
        if !self.ringing {
            if input == [0.0; 2] {
                return input;
            }
            self.wake();
        }
        if self.old_tap.is_none() && self.tap.delay != self.delay {
            self.old_tap = Some((self.tap, self.fade));
            self.tap = self.tap.moved_to(self.delay, self.fade);
        }
        let mut echo = self.read(self.tap);
        self.tap.past += 1;
        if let Some((mut old, left)) = self.old_tap.take() {
            let share = left as f64 / self.fade as f64;
            let old_echo = self.read(old);
            for side in 0..2 {
                echo[side] += share * (old_echo[side] - echo[side]);
            }
            old.past += 1;
            self.old_tap = (left > 1).then_some((old, left - 1));
        }

        self.sound.advance();
        let [feedback, pace] = self.sound.now();
        let mut written = [0.0; 2];
        for side in 0..2 {
            let dulled = self.highs[side].next(echo[side], pace);
            echo[side] = dulled - self.lows[side].next(dulled, self.low_cut);
            written[side] = or_silence(input[side] + feedback * echo[side]);
        }
        self.line[self.at] = written;
        self.at = (self.at + 1) % self.line.len();
        self.quiet = if written == [0.0; 2] {
            self.quiet + 1
        } else {
            0
        };
        self.ringing = self.quiet <= self.tap.delay || self.old_tap.is_some();
        echo
    }

    /// Starts again after a silence, without the echoes from before it.
    fn wake(&mut self) {
        self.ringing = true;
        self.quiet = 0;
        self.highs = Default::default();
        self.lows = Default::default();
        self.tap = Tap {
            delay: self.delay,
            past: self.fade as i64 - self.delay as i64,
        };
    }

    fn read(&self, tap: Tap) -> [f64; 2] {
        if tap.past <= 0 {
            return [0.0; 2];
        }
        let start = self.at + self.line.len() - tap.delay;
        let gain = (tap.past as f64 / self.fade as f64).min(1.0);
        self.line[start % self.line.len()].map(|sample| sample * gain)
    }
}

impl Tap {
    /// Moving back must not repeat what has already been heard, apart from a
    /// moment to fade in with.
    fn moved_to(self, delay: usize, fade: usize) -> Self {
        Self {
            delay,
            past: self.past.min(fade as i64) + self.delay as i64 - delay as i64,
        }
    }
}

fn frames(time: NoteLength, tempo: f64, sample_rate: f64) -> usize {
    (time.beats() * 60.0 / tempo * sample_rate).round() as usize
}

/// The feedback, and the pace for the tone.
fn sound(settings: &Delay, sample_rate: f64) -> [f64; 2] {
    let hz = around(4000.0, 5.0, settings.tone);
    [settings.feedback / 100.0, Smoother::pace(hz, sample_rate)]
}
