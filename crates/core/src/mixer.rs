//! Gives each track its level and its place between left and right.

use serde::{Deserialize, Serialize};

use crate::TRACKS;
use crate::glide::Glide;
use crate::kit::{Kit, Knob};

/// Which tracks are muted and which are soloed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Silencing {
    pub muted: [bool; TRACKS],
    pub soloed: [bool; TRACKS],
}

impl Silencing {
    /// Whether a track can be heard: it isn't muted, and if any tracks are
    /// soloed, it is one of them.
    pub fn is_audible(&self, track: usize) -> bool {
        !self.muted[track] && (self.soloed[track] || !self.soloed.contains(&true))
    }
}

pub(crate) struct Mixer([Glide<2>; TRACKS]);

impl Mixer {
    pub fn new(sample_rate: f64, kit: &Kit, silencing: &Silencing) -> Self {
        Self(std::array::from_fn(|track| {
            Glide::new(gains(kit, silencing, track), sample_rate)
        }))
    }

    /// Moves to new settings: smoothly on tracks that are `ringing`, and at
    /// once on silent ones, so that their next hit is right from its start.
    pub fn set(&mut self, kit: &Kit, silencing: &Silencing, ringing: impl Fn(usize) -> bool) {
        for (track, glide) in self.0.iter_mut().enumerate() {
            let gains = gains(kit, silencing, track);
            if ringing(track) {
                glide.go_to(gains);
            } else {
                glide.jump_to(gains);
            }
        }
    }

    /// Turns a sample of each voice into left and right for each track.
    pub fn next_frame(&mut self, voices: [f64; TRACKS]) -> [[f64; 2]; TRACKS] {
        std::array::from_fn(|track| {
            let glide = &mut self.0[track];
            glide.advance();
            glide.now().map(|gain| voices[track] * gain)
        })
    }
}

/// How loud a track is on the left and on the right.
fn gains(kit: &Kit, silencing: &Silencing, track: usize) -> [f64; 2] {
    if !silencing.is_audible(track) {
        return [0.0; 2];
    }
    let level = kit.voice(track).amount(Knob::Level);
    // The squares always add up to 2, which keeps the loudness the same
    // wherever the track is placed.
    let pan = kit.get(track, Knob::Pan) / 100.0;
    [level * (1.0 - pan).sqrt(), level * (1.0 + pan).sqrt()]
}
