//! Sending commands to the renderer.

use std::sync::Arc;

use super::Controller;
use crate::messages::{COMMANDS, Command};

impl Controller {
    /// Adds a command to those that [`Self::send_batch`] will send.
    ///
    /// The renderer must not free memory, so a sample sent to it is kept here
    /// too, until [`Self::free_samples`].
    pub(super) fn send(&mut self, command: Command) {
        if let Command::SetSound { to, .. } = &command
            && let Some(sampled) = to.sampled()
        {
            let sample = &sampled.sample;
            if !self.lent.iter().any(|lent| Arc::ptr_eq(lent, sample)) {
                self.lent.push(sample.clone());
            }
        }
        self.batch.push(command);
    }

    /// Sends everything that one action has led to. It reaches the renderer all
    /// at once, so that nothing is ever played half changed.
    pub(super) fn send_batch(&mut self) {
        if !self.batch.is_empty() {
            assert!(self.batch.len() <= COMMANDS, "it would never fit");
            self.unsent.push_back(std::mem::take(&mut self.batch));
        }
        self.send_waiting();
    }

    pub(super) fn send_waiting(&mut self) {
        while let Some(batch) = self.unsent.front() {
            let Ok(room) = self.commands.write_chunk_uninit(batch.len()) else {
                return;
            };
            room.fill_from_iter(self.unsent.pop_front().into_iter().flatten());
        }
    }

    /// Frees the samples that nobody but [`Self::lent`] has any more. Nobody can
    /// get them back after that, because there is nothing left to copy them from.
    pub(super) fn free_samples(&mut self) {
        self.lent.retain(|sample| Arc::strong_count(sample) > 1);
    }
}
