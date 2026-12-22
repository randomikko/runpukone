//! The shared reverb and delay, and how much of each track goes to them.

mod echoes;
mod room;

use std::f64::consts::TAU;

use crate::TRACKS;
use crate::effects::{Delay, Effects, Reverb, Sends};
use crate::glide::Glide;
use echoes::Echoes;
use room::Room;

/// Below this (-120 dB) what goes round in an effect becomes true silence, so
/// that every tail ends.
const SILENCE: f64 = 1e-6;

pub(crate) struct SendEffects {
    sends: [Glide<2>; TRACKS],
    room: Room,
    echoes: Echoes,
}

impl SendEffects {
    /// Allocates all the memory the effects will ever need.
    pub fn new(sample_rate: f64, effects: &Effects, tempo: f64) -> Self {
        Self {
            sends: std::array::from_fn(|track| {
                Glide::new(gains(&effects.sends[track]), sample_rate)
            }),
            room: Room::new(sample_rate, &effects.reverb),
            echoes: Echoes::new(sample_rate, &effects.delay, tempo),
        }
    }

    /// Changes smoothly if the track is `ringing`, and at once if it is
    /// silent, so that its next hit is right from its start.
    pub fn set_sends(&mut self, track: usize, sends: &Sends, ringing: bool) {
        if ringing {
            self.sends[track].go_to(gains(sends));
        } else {
            self.sends[track].jump_to(gains(sends));
        }
    }

    pub fn set_reverb(&mut self, reverb: &Reverb) {
        self.room.set(reverb);
    }

    pub fn set_delay(&mut self, delay: &Delay, tempo: f64) {
        self.echoes.set(delay, tempo);
    }

    /// Whether anything is left of what has been sent.
    pub fn is_ringing(&self) -> bool {
        self.room.is_ringing() || self.echoes.is_ringing()
    }

    /// Takes in a frame of each track, and gives what comes back from the
    /// effects.
    pub fn next_frame(&mut self, tracks: &[[f64; 2]; TRACKS]) -> [f64; 2] {
        let (mut to_room, mut to_echoes) = ([0.0; 2], [0.0; 2]);
        for (send, track) in self.sends.iter_mut().zip(tracks) {
            send.advance();
            let [room, echoes] = send.now();
            for side in 0..2 {
                to_room[side] += track[side] * room;
                to_echoes[side] += track[side] * echoes;
            }
        }
        let room = self.room.next(to_room);
        let echoes = self.echoes.next(to_echoes);
        [room[0] + echoes[0], room[1] + echoes[1]]
    }
}

/// Loudness follows the square of a send, which leaves room for small amounts.
fn gains(sends: &Sends) -> [f64; 2] {
    [sends.reverb, sends.delay].map(|amount| (amount / 100.0).powi(2))
}

/// `middle` with the knob in the middle, and `times` as much or as little at
/// its ends.
fn around(middle: f64, times: f64, knob: f64) -> f64 {
    middle * times.powf(knob / 50.0 - 1.0)
}

/// Makes a sample that is as good as silent truly silent.
fn or_silence(sample: f64) -> f64 {
    if sample.abs() < SILENCE { 0.0 } else { sample }
}

/// A gentle low-pass filter that is stable however it is changed, and never
/// makes any frequency louder. What it takes away is a high-pass filter.
#[derive(Clone, Copy, Default)]
struct Smoother(f64);

impl Smoother {
    /// How far to follow the input in each frame, for a cutoff in hertz.
    fn pace(hz: f64, sample_rate: f64) -> f64 {
        1.0 - (-TAU * hz / sample_rate).exp()
    }

    fn next(&mut self, input: f64, pace: f64) -> f64 {
        self.0 += pace * (input - self.0);
        // Left alone, it would shrink for ever, down to numbers so small that
        // processors are slow with them.
        if self.0.abs() < 1e-15 {
            self.0 = 0.0;
        }
        self.0
    }
}
