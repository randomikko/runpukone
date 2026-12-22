//! Drives the core the way the app does: actions in, audio and reports out.
#![allow(dead_code)]

use runpukone_core::{Action, Controller, Hit, Renderer, new_core};

pub struct Rig {
    pub controller: Controller,
    pub renderer: Renderer,
    pub left: Vec<f64>,
    pub right: Vec<f64>,
    pub hits: Vec<Hit>,
    block: usize,
}

impl Rig {
    pub fn new(sample_rate: f64) -> Self {
        Self::with_block(sample_rate, 256)
    }

    pub fn with_block(sample_rate: f64, block: usize) -> Self {
        let (controller, renderer) = new_core(sample_rate);
        Self {
            controller,
            renderer,
            left: vec![],
            right: vec![],
            hits: vec![],
            block,
        }
    }

    pub fn act(&mut self, action: Action) -> &mut Self {
        self.controller.apply(action);
        self
    }

    pub fn steps(&mut self, steps: &[usize]) -> &mut Self {
        for &step in steps {
            self.act(Action::ToggleStep { track: 0, step });
        }
        self
    }

    /// Renders `frames` more frames, appending to `left`, `right` and `hits`.
    pub fn render(&mut self, frames: usize) -> &mut Self {
        let end = self.left.len() + frames;
        while self.left.len() < end {
            let start = self.left.len();
            let stop = end.min(start + self.block);
            self.left.resize(stop, 0.0);
            self.right.resize(stop, 0.0);
            self.renderer
                .render(&mut self.left[start..], &mut self.right[start..]);
            self.controller.update(stop as u64);
            self.hits.extend(self.controller.take_hits());
        }
        self
    }

    pub fn hit_frames(&self) -> Vec<u64> {
        self.hits.iter().map(|h| h.frame).collect()
    }
}
