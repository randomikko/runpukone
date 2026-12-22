//! A reverb: a network of delay lines that feed each other, so that every
//! reflection splits into many more.

use super::{Smoother, around, or_silence};
use crate::effects::Reverb;
use crate::glide::Glide;

const LINES: usize = 16;
/// The length of each line in milliseconds: the ways that sound can take
/// across the room. They have little in common, so that reflections don't pile
/// up into tones.
const LINE_MS: [f64; LINES] = [
    17.3, 19.1, 21.7, 23.9, 26.9, 29.3, 32.3, 35.9, 39.7, 43.1, 47.9, 52.1, 57.3, 63.7, 70.1, 78.9,
];
/// Which side each line takes its sound from and gives it to, so that both
/// sides get short lines as well as long ones.
const LINE_SIDE: [usize; LINES] = [0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0];
/// Turning some lines upside down keeps the lines from adding up to a bump.
const LINE_SIGN: [f64; LINES] = [
    1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, 1.0, 1.0, -1.0, -1.0, -1.0, -1.0,
];
/// These smear each hit before it enters the lines, differently on each side,
/// so that single reflections can't be told apart.
const SMEAR_MS: [[f64; 4]; 2] = [[4.77, 3.59, 12.73, 9.31], [5.11, 3.37, 11.93, 9.97]];
/// Kicks would turn the reverb to mud without this.
const LOW_CUT_HZ: f64 = 150.0;

pub(super) struct Room {
    sample_rate: f64,
    low_cut: f64,
    lows: [Smoother; 2],
    smears: [[Smear; 4]; 2],
    lines: [Ring; LINES],
    highs: [Smoother; LINES],
    /// What is left after each line, and last the pace of `highs`.
    sound: Glide<{ LINES + 1 }>,
    /// Frames since something other than silence went into any ring, and how
    /// many of those it takes until they are all silent throughout.
    quiet: usize,
    longest: usize,
    ringing: bool,
}

impl Room {
    pub fn new(sample_rate: f64, settings: &Reverb) -> Self {
        let lines = LINE_MS.map(|ms| Ring::new(ms, sample_rate));
        Self {
            sample_rate,
            low_cut: Smoother::pace(LOW_CUT_HZ, sample_rate),
            lows: Default::default(),
            smears: SMEAR_MS.map(|side| side.map(|ms| Smear(Ring::new(ms, sample_rate)))),
            longest: lines.iter().map(|line| line.samples.len()).max().unwrap(),
            lines,
            highs: Default::default(),
            sound: Glide::new(sound(settings, sample_rate), sample_rate),
            quiet: 0,
            ringing: false,
        }
    }

    pub fn set(&mut self, settings: &Reverb) {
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
        if !self.ringing && input == [0.0; 2] {
            return input;
        }
        let mut silent = true;
        let mut entering = [0.0; 2];
        for side in 0..2 {
            let mut sample = input[side] - self.lows[side].next(input[side], self.low_cut);
            for smear in &mut self.smears[side] {
                sample = smear.next(sample, &mut silent);
            }
            entering[side] = sample;
        }

        self.sound.advance();
        let sound = self.sound.now();
        let mut reflections = [0.0; LINES];
        let mut output = [0.0; 2];
        for line in 0..LINES {
            let sample = self.highs[line].next(self.lines[line].oldest(), sound[LINES]);
            reflections[line] = sample * sound[line];
            output[LINE_SIDE[line]] += reflections[line] * LINE_SIGN[line];
        }
        spread(&mut reflections);
        for line in 0..LINES {
            // Eight lines on each side share what enters.
            let entering = entering[LINE_SIDE[line]] * 0.125_f64.sqrt();
            self.lines[line].replace(reflections[line] + entering, &mut silent);
        }

        self.quiet = if silent { self.quiet + 1 } else { 0 };
        self.ringing = self.quiet < self.longest;
        if !self.ringing {
            self.lows = Default::default();
            self.highs = Default::default();
        }
        output
    }
}

/// Mixes every line into every other (a Hadamard matrix). This moves energy
/// around but never adds any, so the reverb dies away whatever its settings.
fn spread(lines: &mut [f64; LINES]) {
    let mut half = LINES / 2;
    while half > 0 {
        for block in lines.chunks_exact_mut(2 * half) {
            let (a, b) = block.split_at_mut(half);
            for (a, b) in a.iter_mut().zip(b) {
                (*a, *b) = (*a + *b, *a - *b);
            }
        }
        half /= 2;
    }
    for line in lines {
        *line /= (LINES as f64).sqrt();
    }
}

/// The latest samples, as many as fit.
struct Ring {
    samples: Box<[f64]>,
    at: usize,
}

impl Ring {
    fn new(ms: f64, sample_rate: f64) -> Self {
        let length = (ms / 1000.0 * sample_rate).round().max(1.0) as usize;
        Self {
            samples: vec![0.0; length].into(),
            at: 0,
        }
    }

    fn oldest(&self) -> f64 {
        self.samples[self.at]
    }

    /// Puts a sample in place of the oldest. Clears `silent` if there is
    /// something in it.
    fn replace(&mut self, sample: f64, silent: &mut bool) {
        let sample = or_silence(sample);
        *silent &= sample == 0.0;
        self.samples[self.at] = sample;
        self.at += 1;
        if self.at == self.samples.len() {
            self.at = 0;
        }
    }
}

/// Spreads a sound out in time without colouring it (an all-pass filter).
struct Smear(Ring);

impl Smear {
    fn next(&mut self, input: f64, silent: &mut bool) -> f64 {
        const AMOUNT: f64 = 0.6;
        let old = self.0.oldest();
        let new = input - AMOUNT * old;
        self.0.replace(new, silent);
        old + AMOUNT * new
    }
}

/// What is left after each line, and the pace for the tone.
fn sound(settings: &Reverb, sample_rate: f64) -> [f64; LINES + 1] {
    // Until the low end is 60 dB quieter: 0.3 to 7.5 seconds.
    let seconds = around(1.5, 5.0, settings.decay);
    let hz = around(5000.0, 4.0, settings.tone);
    std::array::from_fn(|line| match LINE_MS.get(line) {
        Some(ms) => 10_f64.powf(-3.0 * ms / 1000.0 / seconds),
        None => Smoother::pace(hz, sample_rate),
    })
}
