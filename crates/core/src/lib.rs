//! The Runpukone core: everything except the window and the sound card.
//!
//! It comes in two halves joined by lock-free queues. The [`Controller`] lives
//! with the interface and takes [`Action`]s. The [`Renderer`] lives in the
//! audio callback and produces sound.

mod controller;
mod kick;
mod messages;
mod renderer;
mod sequencer;

pub use controller::{Action, Controller, State};
pub use messages::Hit;
pub use renderer::Renderer;

pub const STEPS: usize = 16;
pub const TRACKS: usize = 1;
pub const TEMPO_RANGE: std::ops::RangeInclusive<f64> = 40.0..=240.0;
pub const DEFAULT_TEMPO: f64 = 120.0;

/// Creates both halves of a core that renders at `sample_rate`.
pub fn new_core(sample_rate: f64) -> (Controller, Renderer) {
    let (command_tx, command_rx) = rtrb::RingBuffer::new(1024);
    let (report_tx, report_rx) = rtrb::RingBuffer::new(4096);
    (
        Controller::new(command_tx, report_rx),
        Renderer::new(sample_rate, command_rx, report_tx),
    )
}
