//! Sending commands to the renderer.

use super::Controller;
use crate::messages::{COMMANDS, Command};

impl Controller {
    /// Adds a command to those that [`Self::send_batch`] will send.
    pub(super) fn send(&mut self, command: Command) {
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
            if self.commands.push_entire_slice(batch).is_err() {
                return;
            }
            self.unsent.pop_front();
        }
    }
}
