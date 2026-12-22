//! Distortion for the whole beat.

use crate::glide::Glide;

/// How far the wave is pushed into the curve at the bottom of the range, where
/// it stays practically straight, and at the top, where it is nearly square.
const PUSH: [f64; 2] = [0.2, 20.0];
/// The level that comes out as loud as it went in, however hard it is pushed.
/// Quieter sounds come out louder and louder ones quieter, so that a beat is
/// about as loud as before.
const LEVEL: f64 = 0.3;

/// At a drive of 0 it lets everything through untouched. Otherwise its filters
/// smear a hit over a few samples, the most of it 3 or 4 samples late. That is
/// less than a tenth of a millisecond, so nothing makes up for it.
pub(crate) struct Drive {
    /// How much of the driven sound there is, 0 or 1 except while that changes,
    /// and the exponent of the push.
    settings: Glide<2>,
    push: f64,
    makeup: f64,
    sides: [Oversampler; 2],
    /// Frames since something was last heard.
    silence: u32,
}

impl Drive {
    /// `amount` goes from 0 to 1.
    pub fn new(sample_rate: f64, amount: f64) -> Self {
        let mut drive = Self {
            settings: Glide::new(settings(amount, 0.0), sample_rate),
            push: 0.0,
            makeup: 0.0,
            sides: [Oversampler::default(); 2],
            silence: u32::MAX,
        };
        drive.update_curve();
        drive
    }

    /// Moves to a new amount: smoothly while something sounds, and at once in
    /// silence, so that the next hit is right from its start.
    pub fn set(&mut self, amount: f64) {
        /// More than the time that a low note takes to cross zero.
        const SILENT_FRAMES: u32 = 1000;
        let settings = settings(amount, self.settings.now()[1]);
        if self.silence >= SILENT_FRAMES {
            self.settings.jump_to(settings);
            self.update_curve();
        } else {
            self.settings.go_to(settings);
        }
    }

    pub fn next_frame(&mut self, frame: [f64; 2]) -> [f64; 2] {
        /// Below this a sound is inaudible (-100 dB).
        const SILENCE: f64 = 1e-5;
        self.silence = if frame.iter().all(|side| side.abs() < SILENCE) {
            self.silence.saturating_add(1)
        } else {
            0
        };
        if self.settings.advance() {
            self.update_curve();
        }
        let [wet, _] = self.settings.now();
        if wet == 0.0 {
            self.sides = [Oversampler::default(); 2];
            return frame;
        }
        let curve = |x: f64| (x * self.push).tanh() * self.makeup;
        std::array::from_fn(|side| {
            let dry = frame[side];
            let driven = self.sides[side].process(dry, curve);
            dry + (driven - dry) * wet
        })
    }

    fn update_curve(&mut self) {
        let [_, exponent] = self.settings.now();
        self.push = PUSH[0] * (PUSH[1] / PUSH[0]).powf(exponent);
        self.makeup = LEVEL / (LEVEL * self.push).tanh();
    }
}

/// Turning drive all the way down fades the driven sound out as it is, with the
/// exponent `now` at.
fn settings(amount: f64, now: f64) -> [f64; 2] {
    if amount > 0.0 {
        [1.0, amount]
    } else {
        [0.0, now]
    }
}

/// Bends a wave at 4 times the sample rate. The overtones that this makes would
/// otherwise fold back into false notes.
#[derive(Clone, Copy, Default)]
struct Oversampler {
    up: HalfBand<3>,
    up_again: HalfBand<2>,
    down: HalfBand<2>,
    down_again: HalfBand<3>,
}

/// These filters cut off just above what can be heard: 70 dB down from 0.53
/// times the sample rate on.
const STEEP: [[f64; 2]; 3] = [
    [0.079109233763, 0.272639754299],
    [0.494550609301, 0.685638485869],
    [0.831631986474, 0.946356666182],
];
/// And these, between 2 and 4 times the sample rate, have more room.
const GENTLE: [[f64; 2]; 2] = [
    [0.067013490646, 0.246876758233],
    [0.499129126676, 0.809598426383],
];

impl Oversampler {
    fn process(&mut self, x: f64, curve: impl Fn(f64) -> f64) -> f64 {
        let doubled = self.up.double(&STEEP, x).map(|x| {
            let bent = self.up_again.double(&GENTLE, x).map(&curve);
            self.down.halve(&GENTLE, bent)
        });
        self.down_again.halve(&STEEP, doubled)
    }
}

/// Doubles or halves the sample rate, keeping only what lies below half of the
/// lower rate. It consists of two chains of all-pass filters, whose outputs add
/// up at low frequencies and cancel out at high ones. (A polyphase elliptic
/// half-band filter.)
#[derive(Clone, Copy)]
struct HalfBand<const N: usize> {
    /// For each chain, the latest input followed by each filter's output.
    chains: [([f64; N], f64); 2],
}

impl<const N: usize> Default for HalfBand<N> {
    fn default() -> Self {
        Self {
            chains: [([0.0; N], 0.0); 2],
        }
    }
}

impl<const N: usize> HalfBand<N> {
    fn double(&mut self, coefficients: &[[f64; 2]; N], x: f64) -> [f64; 2] {
        [0, 1].map(|chain| self.pass(coefficients, chain, x))
    }

    fn halve(&mut self, coefficients: &[[f64; 2]; N], [first, second]: [f64; 2]) -> f64 {
        let first = self.pass(coefficients, 1, first);
        (self.pass(coefficients, 0, second) + first) / 2.0
    }

    fn pass(&mut self, coefficients: &[[f64; 2]; N], chain: usize, mut x: f64) -> f64 {
        let (inputs, last_output) = &mut self.chains[chain];
        for i in 0..N {
            let before = std::mem::replace(&mut inputs[i], x);
            let output_before = inputs.get(i + 1).copied().unwrap_or(*last_output);
            x = before + coefficients[i][chain] * (x - output_before);
        }
        *last_output = x;
        x
    }
}
