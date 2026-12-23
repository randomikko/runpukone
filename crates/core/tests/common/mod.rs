//! Drives the core the way the app does: actions in, audio and reports out.
#![allow(dead_code)]

pub mod app;

use runpukone_core::{Action, Controller, Hit, Renderer, new_core_with_seed};
use std::fs;
use std::path::Path;

// Tracks, in the order given in the spec.
pub const KICK: usize = 0;
pub const SNARE: usize = 1;
pub const CLAP: usize = 2;
pub const CLOSED_HAT: usize = 3;
pub const OPEN_HAT: usize = 4;
pub const TOM: usize = 5;
pub const RIMSHOT: usize = 6;
pub const COWBELL: usize = 7;

pub struct Rig {
    pub controller: Controller,
    pub renderer: Renderer,
    pub left: Vec<f64>,
    pub right: Vec<f64>,
    pub hits: Vec<Hit>,
    /// How many frames what is heard trails what has been rendered.
    pub latency: usize,
    block: usize,
}

impl Rig {
    pub fn new(sample_rate: f64) -> Self {
        Self::with_block(sample_rate, 256)
    }

    pub fn with_block(sample_rate: f64, block: usize) -> Self {
        Self::with_seed(sample_rate, block, 1)
    }

    /// The seed decides which steps with a probability play.
    pub fn with_seed(sample_rate: f64, block: usize, seed: u64) -> Self {
        let (controller, renderer) = new_core_with_seed(sample_rate, seed);
        Self {
            controller,
            renderer,
            left: vec![],
            right: vec![],
            hits: vec![],
            latency: 0,
            block,
        }
    }

    pub fn act(&mut self, action: Action) -> &mut Self {
        self.controller.apply(action);
        self
    }

    /// Toggles steps on the kick track.
    pub fn steps(&mut self, steps: &[usize]) -> &mut Self {
        self.track_steps(KICK, steps)
    }

    pub fn track_steps(&mut self, track: usize, steps: &[usize]) -> &mut Self {
        for &step in steps {
            self.act(Action::ToggleStep { track, step });
        }
        self
    }

    /// Turns on every step of every track.
    pub fn all_steps(&mut self) -> &mut Self {
        for track in 0..8 {
            self.track_steps(track, &(0..16).collect::<Vec<_>>());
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
            let heard = stop.saturating_sub(self.latency);
            self.controller.update(heard as u64);
            self.hits.extend(self.controller.take_hits());
        }
        self
    }

    pub fn hit_frames(&self) -> Vec<u64> {
        self.hits.iter().map(|h| h.frame).collect()
    }
}

/// Pattern 1 has a kick on its first step, pattern 2 a snare, and so on.
pub fn one_voice_each() -> Rig {
    let mut rig = Rig::with_block(48_000.0, 1000);
    for track in 0..8 {
        rig.act(Action::ChoosePattern(track))
            .track_steps(track, &[0]);
    }
    rig.act(Action::ChoosePattern(0));
    rig
}

/// Which track played when. After [`one_voice_each`], that tells which pattern
/// played in each bar.
pub fn bars(rig: &Rig) -> Vec<(u64, usize)> {
    rig.hits.iter().map(|hit| (hit.frame, hit.track)).collect()
}

pub fn peak(audio: &[f64]) -> f64 {
    audio.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

pub fn loudness(audio: &[f64]) -> f64 {
    (audio.iter().map(|s| s * s).sum::<f64>() / audio.len() as f64).sqrt()
}

/// The biggest jump between two neighbouring samples.
pub fn biggest_jump(audio: &[f64]) -> f64 {
    audio
        .windows(2)
        .fold(0.0, |jump, w| (w[1] - w[0]).abs().max(jump))
}

/// Lets nothing be added to a folder, or a file be changed.
#[cfg(unix)]
pub fn lock(path: &Path) {
    change_mode(path, |mode| mode & !0o222);
}

#[cfg(unix)]
pub fn unlock(path: &Path) {
    change_mode(path, |mode| mode | 0o200);
}

#[cfg(unix)]
fn change_mode(path: &Path, change: fn(u32) -> u32) {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(path).unwrap().permissions().mode();
    fs::set_permissions(path, fs::Permissions::from_mode(change(mode))).unwrap();
}

/// Lets nothing be added to a folder, or a file be changed.
#[cfg(windows)]
pub fn lock(path: &Path) {
    match path.is_dir() {
        // Everyone is denied adding files and folders.
        true => icacls(path, &["/deny", "*S-1-1-0:(WD,AD)"]),
        false => set_readonly(path, true),
    }
}

#[cfg(windows)]
pub fn unlock(path: &Path) {
    match path.is_dir() {
        true => icacls(path, &["/remove:d", "*S-1-1-0"]),
        false => set_readonly(path, false),
    }
}

/// Windows ignores the read-only attribute of a folder, so its access list has
/// to be changed.
#[cfg(windows)]
fn icacls(path: &Path, change: &[&str]) {
    let mut icacls = std::process::Command::new("icacls");
    let output = icacls.arg(path).args(change).output().unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[cfg(windows)]
fn set_readonly(path: &Path, readonly: bool) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(readonly);
    fs::set_permissions(path, permissions).unwrap();
}
