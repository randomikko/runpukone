//! The end of the signal path, which the whole mix goes through.

use crate::drive::Drive;
use crate::effects::{DRIVE_RANGE, Effects};

/// The loudest that the output ever gets, 0.1 dB below full scale. It is a
/// fraction that 32-bit floats and 24-bit integers hold exactly, so rounding to
/// them can't end up above it either.
pub const LIMITER_CEILING: f64 = 253.0 / 256.0;

/// Drive and then the limiter.
pub(crate) struct Master {
    drive: Drive,
    limiter: Limiter,
}

impl Master {
    pub fn new(sample_rate: f64, effects: &Effects) -> Self {
        Self {
            drive: Drive::new(sample_rate, drive_amount(effects)),
            limiter: Limiter::new(sample_rate),
        }
    }

    pub fn set(&mut self, effects: &Effects) {
        self.drive.set(drive_amount(effects));
    }

    /// Turns a frame of the mix, left and right, into the final output.
    pub fn next_frame(&mut self, mix: [f64; 2]) -> [f64; 2] {
        /// Far beyond any real mix. Much bigger numbers would become infinite in
        /// the filters, which would then never recover.
        const LOUDEST: f64 = 1e6;
        let mix = mix.map(|side| match side.is_nan() {
            true => 0.0,
            false => side.clamp(-LOUDEST, LOUDEST),
        });
        self.limiter.next_frame(self.drive.next_frame(mix))
    }
}

/// 0 to 1.
fn drive_amount(effects: &Effects) -> f64 {
    effects.drive / DRIVE_RANGE.end()
}

/// Turns the sound down just enough to keep it below the ceiling, and back up
/// again once the loud moment is over. It acts at once instead of looking
/// ahead, so it doesn't delay the sound. Anything that stays below the ceiling
/// while the gain is at 1 comes out exactly as it went in.
struct Limiter {
    gain: f64,
    /// Frames until the gain may start to rise.
    hold: u32,
    /// Frames to hold the gain for.
    hold_length: u32,
    /// How much of the distance to 1 is left after a frame of rising.
    release: f64,
}

impl Limiter {
    /// Longer than half a wave of the lowest notes, so that the gain stays put
    /// between their peaks and doesn't bend their shape.
    const HOLD_SECONDS: f64 = 0.015;
    const RELEASE_SECONDS: f64 = 0.08;

    fn new(sample_rate: f64) -> Self {
        Self {
            gain: 1.0,
            hold: 0,
            hold_length: (Self::HOLD_SECONDS * sample_rate) as u32,
            release: (-1.0 / (Self::RELEASE_SECONDS * sample_rate)).exp(),
        }
    }

    /// Both sides get the same gain, so that nothing moves between them.
    fn next_frame(&mut self, frame: [f64; 2]) -> [f64; 2] {
        if self.hold > 0 {
            self.hold -= 1;
        } else if self.gain < 1.0 {
            self.gain = 1.0 - (1.0 - self.gain) * self.release;
            // It would otherwise take for ever to get all the way.
            if self.gain > 0.999_999 {
                self.gain = 1.0;
            }
        }
        let peak = frame[0].abs().max(frame[1].abs());
        if peak * self.gain > LIMITER_CEILING {
            self.gain = LIMITER_CEILING / peak;
            self.hold = self.hold_length;
        }
        // The product can be a rounding error above the ceiling.
        frame.map(|side| (side * self.gain).clamp(-LIMITER_CEILING, LIMITER_CEILING))
    }
}
