/// Values that move to new ones over a moment, so that a change made while a
/// voice sounds doesn't click.
pub(crate) struct Glide<const N: usize> {
    now: [f64; N],
    target: [f64; N],
    /// Frames until `now` reaches `target`.
    left: u32,
    /// Frames that a move takes.
    length: u32,
}

impl<const N: usize> Glide<N> {
    const SECONDS: f64 = 0.02;

    pub fn new(values: [f64; N], sample_rate: f64) -> Self {
        Self {
            now: values,
            target: values,
            left: 0,
            length: (Self::SECONDS * sample_rate) as u32 + 1,
        }
    }

    pub fn now(&self) -> [f64; N] {
        self.now
    }

    /// Changes to `target`: smoothly from wherever the values are now if what
    /// they shape is `ringing`, and at once if it is silent, so that the next hit
    /// is right from its start.
    pub fn set(&mut self, target: [f64; N], ringing: bool) {
        if !ringing {
            self.now = target;
            self.target = target;
            self.left = 0;
        } else if target != self.target {
            self.target = target;
            self.left = self.length;
        }
    }

    /// Moves on by a frame. Returns whether the values changed.
    pub fn advance(&mut self) -> bool {
        match self.left {
            0 => return false,
            // Lands exactly, without rounding errors.
            1 => self.now = self.target,
            left => {
                for (now, target) in self.now.iter_mut().zip(self.target) {
                    *now += (target - *now) / f64::from(left);
                }
            }
        }
        self.left -= 1;
        true
    }
}
