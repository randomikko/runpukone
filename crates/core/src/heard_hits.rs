//! Keeps track of when the hits on the grid are heard.

use std::collections::VecDeque;

use crate::{STEPS, TRACKS};

/// The latest hit of a step to have been heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeardHit {
    /// How many frames ago it was heard.
    pub since: u64,
    /// How many frames after the step's hit before it. `None` for the first one
    /// since playback started, and after another pattern has used the same place.
    pub gap: Option<u64>,
}

/// A hit that belongs to a step on the grid.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StepHit {
    pub frame: u64,
    pub pattern: usize,
    pub track: usize,
    pub step: usize,
}

#[derive(Clone, Copy)]
struct Latest {
    pattern: usize,
    frame: u64,
    /// When it was heard, on [`HeardHits::clock`].
    heard_at: u64,
    gap: Option<u64>,
}

pub(crate) struct HeardHits {
    /// Hits that have been rendered but not heard yet.
    coming: VecDeque<StepHit>,
    /// The latest hit to have been heard at each place on the grid, whichever
    /// pattern it belonged to.
    latest: [[Option<Latest>; STEPS]; TRACKS],
    /// The frame that was being heard at the latest update.
    heard: u64,
    /// Counts the frames that have been heard. Moving to an output with a longer
    /// latency takes `heard` back, but this only ever goes forward, so that no
    /// hit seems to be heard anew.
    clock: u64,
}

impl HeardHits {
    pub fn new() -> Self {
        Self {
            coming: VecDeque::new(),
            latest: [[None; STEPS]; TRACKS],
            heard: 0,
            clock: 0,
        }
    }

    pub fn push(&mut self, hit: StepHit) {
        self.coming.push_back(hit);
    }

    /// Takes in that `heard` is the frame now coming out of the speakers.
    pub fn update(&mut self, heard: u64) {
        self.clock += heard.saturating_sub(self.heard);
        self.heard = heard;
        while let Some(hit) = self.coming.pop_front_if(|hit| hit.frame <= heard) {
            let latest = &mut self.latest[hit.track][hit.step];
            let before = latest.filter(|before| before.pattern == hit.pattern);
            *latest = Some(Latest {
                pattern: hit.pattern,
                frame: hit.frame,
                heard_at: self.clock - (heard - hit.frame),
                gap: before.map(|before| hit.frame - before.frame),
            });
        }
    }

    /// Forgets all hits, also those on their way.
    pub fn clear(&mut self) {
        self.coming.clear();
        self.latest = [[None; STEPS]; TRACKS];
    }

    pub fn get(&self, pattern: usize, track: usize, step: usize) -> Option<HeardHit> {
        let hit = self.latest[track][step].filter(|hit| hit.pattern == pattern)?;
        Some(HeardHit {
            since: self.clock - hit.heard_at,
            gap: hit.gap,
        })
    }
}
