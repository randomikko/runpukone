//! Sending reports to the controller.

use std::collections::VecDeque;

use rtrb::Producer;

use crate::messages::{REPORTS, Report};

/// How many of the latest reports are kept while the queue is full. There are at
/// most 33 to a step, so at 400 BPM this is more than an output with a latency
/// of two seconds holds back and the longest pattern gives in one round. It
/// leaves room in an empty queue for what happens while they are being sent.
const WAITING: usize = REPORTS / 4 * 3;

/// The renderer's end of the queue of reports.
///
/// The interface stops reading while its window can't be seen, and the queue
/// fills up. From then on the latest reports wait here, where new ones replace
/// the oldest. Once there is room again they are all sent, and they are enough
/// to put the controller right: they reach back past what is being heard, and
/// at least once around the pattern.
pub(crate) struct Reports {
    queue: Producer<Report>,
    /// Sent before anything newer. Never more than [`WAITING`], for which there
    /// is room from the start, so that nothing is allocated later.
    waiting: VecDeque<Report>,
}

impl Reports {
    pub fn new(queue: Producer<Report>) -> Self {
        Self {
            queue,
            waiting: VecDeque::with_capacity(WAITING),
        }
    }

    pub fn send(&mut self, report: Report) {
        // Kept in order, also if there is room again by now.
        if self.waiting.is_empty() && self.queue.push(report).is_ok() {
            return;
        }
        if self.waiting.len() == WAITING {
            self.waiting.pop_front();
        }
        self.waiting.push_back(report);
    }

    /// Sends as many of those waiting as there is room for.
    pub fn send_waiting(&mut self) {
        while let Some(&report) = self.waiting.front() {
            if self.queue.push(report).is_err() {
                return;
            }
            self.waiting.pop_front();
        }
    }
}
