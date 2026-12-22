//! Random numbers for the audio callback: a few additions and multiplications,
//! and no calls to the system.

use std::hash::{BuildHasher, RandomState};

/// SplitMix64, which is good for any seed.
pub(crate) struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Decides whether something with this probability, in percent, happens.
    pub fn happens(&mut self, probability: u8) -> bool {
        // The whole range of numbers is scaled to 0..100, so 0 is never true
        // and 100 always is.
        let drawn = (u128::from(self.next()) * 100) >> 64;
        drawn < u128::from(probability)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }
}

/// A seed that is different every time. Not for the audio callback.
pub(crate) fn new_seed() -> u64 {
    RandomState::new().hash_one(0)
}
