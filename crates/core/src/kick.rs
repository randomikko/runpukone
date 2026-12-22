use std::f64::consts::TAU;

/// Below this a tail is inaudible (-100 dB) and can end.
const SILENCE: f64 = 1e-5;
/// Leaves room for a kick and the one it interrupts to overlap.
const LEVEL: f64 = 0.6;

/// A synthesized kick: a sine that drops quickly in pitch and dies away.
pub(crate) struct Kick {
    sample_rate: f64,
    current: Option<Strike>,
    /// The strike that `current` interrupted, fading out so it doesn't click.
    interrupted: Option<Strike>,
    fade: f64,
    ring: f64,
    punch_drop: f64,
    click_drop: f64,
}

#[derive(Clone, Copy)]
struct Strike {
    /// In cycles, 0 to 1.
    phase: f64,
    loudness: f64,
    loudness_decay: f64,
    /// Hertz on top of the body pitch: a long drop for punch...
    punch: f64,
    /// ...and a very short one that is heard as the beater's click.
    click: f64,
}

impl Kick {
    const BODY_HZ: f64 = 50.0;
    const PUNCH_HZ: f64 = 110.0;
    const CLICK_HZ: f64 = 1200.0;

    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            current: None,
            interrupted: None,
            fade: decay(0.0015, sample_rate),
            ring: decay(0.15, sample_rate),
            punch_drop: decay(0.030, sample_rate),
            click_drop: decay(0.0015, sample_rate),
        }
    }

    pub fn strike(&mut self) {
        if let Some(mut old) = self.current.take() {
            old.loudness_decay = self.fade;
            self.interrupted = Some(old);
        }
        self.current = Some(Strike {
            phase: 0.0,
            loudness: LEVEL,
            loudness_decay: self.ring,
            punch: Self::PUNCH_HZ,
            click: Self::CLICK_HZ,
        });
    }

    pub fn next_sample(&mut self) -> f64 {
        let mut sum = 0.0;
        for slot in [&mut self.current, &mut self.interrupted] {
            let Some(strike) = slot else { continue };
            let pitch = Self::BODY_HZ + strike.punch + strike.click;
            strike.phase = (strike.phase + pitch / self.sample_rate).fract();
            sum += (strike.phase * TAU).sin() * strike.loudness;
            strike.punch *= self.punch_drop;
            strike.click *= self.click_drop;
            strike.loudness *= strike.loudness_decay;
            if strike.loudness < SILENCE {
                *slot = None;
            }
        }
        sum
    }
}

/// The per-sample factor that shrinks a value to 1/e in `seconds`.
fn decay(seconds: f64, sample_rate: f64) -> f64 {
    (-1.0 / (seconds * sample_rate)).exp()
}
