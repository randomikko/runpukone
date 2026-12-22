use super::Sound;
use super::dsp::{Decay, Filter, Noise, Square};

pub(crate) type ClosedHat = Hat<18>;
pub(crate) type OpenHat = Hat<160>;

/// Clashing square waves with only the top left in, like struck metal. The
/// hi-hats differ in `RING`, the milliseconds they take to shrink to 1/e.
#[derive(Clone, Copy)]
pub(crate) struct Hat<const RING: u32> {
    metal: [Square; 6],
    noise: Noise,
    cuts: [Filter; 2],
    fizz_cut: Filter,
    loudness: Decay,
}

impl<const RING: u32> Hat<RING> {
    /// Chosen to share no simple ratios, so that they never sound like a chord.
    const METAL_HZ: [f64; 6] = [328.0, 487.0, 591.0, 836.0, 864.0, 1280.0];
    /// Half start high and half low, so that a strike doesn't begin with a tick.
    const PHASES: [f64; 6] = [0.10, 0.60, 0.25, 0.75, 0.40, 0.90];
}

impl<const RING: u32> Sound for Hat<RING> {
    fn new(sample_rate: f64, noise: Noise) -> Self {
        Self {
            metal: std::array::from_fn(|i| {
                Square::new(Self::METAL_HZ[i], Self::PHASES[i], sample_rate)
            }),
            noise,
            cuts: [Filter::new(7500.0, 0.8, sample_rate); 2],
            fizz_cut: Filter::new(14_000.0, 0.7, sample_rate),
            loudness: Decay::new(1.0, f64::from(RING) / 1000.0, sample_rate),
        }
    }

    fn next_sample(&mut self) -> f64 {
        let metal: f64 = self.metal.iter_mut().map(Square::next).sum();
        let mut sound = 0.6 * metal + 0.5 * self.noise.next();
        for cut in &mut self.cuts {
            sound = cut.next(sound).high;
        }
        self.fizz_cut.next(sound).low * self.loudness.next()
    }

    fn is_over(&self) -> bool {
        self.loudness.is_silent()
    }
}
