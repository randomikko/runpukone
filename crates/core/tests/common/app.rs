//! The app without its window, for the tests of autosave.

use super::Rig;
use runpukone_core::{Action, Autosave, Project};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// The app, as far as autosave is concerned: a core, the project's own file and
/// a folder for recovery files.
pub struct App {
    pub rig: Rig,
    pub path: Option<PathBuf>,
    folder: PathBuf,
    pub autosave: Autosave,
    /// What autosave tells when its problem may have changed.
    changes: Receiver<()>,
}

impl App {
    pub fn launch(folder: &Path) -> Self {
        // Next to no time between copies, so that the tests don't take long.
        let interval = Duration::from_millis(1);
        let (told, changes) = channel();
        let on_change = move || told.send(()).unwrap_or_default();
        Self {
            rig: Rig::new(48_000.0),
            path: None,
            folder: folder.to_owned(),
            autosave: Autosave::start(folder, interval, on_change),
            changes,
        }
    }

    pub fn act(&mut self, action: Action) -> &mut Self {
        self.rig.act(action);
        self.follow()
    }

    pub fn follow(&mut self) -> &mut Self {
        let path = self.path.as_deref();
        self.autosave.follow(&self.rig.controller, path);
        self
    }

    pub fn project(&self) -> &Project {
        &self.rig.controller.state().project
    }

    pub fn save(&mut self, path: &Path) -> &mut Self {
        self.rig.controller.save(path).unwrap();
        self.path = Some(path.to_owned());
        self.follow()
    }

    pub fn restore(&mut self) -> &mut Self {
        self.path = self.autosave.restore(&mut self.rig.controller);
        self.follow()
    }

    /// Waits until autosave has told about a new problem, or that there is none
    /// any more.
    pub fn wait_for_change(&self) {
        // Told within moments. The limit is only there to end a failing test.
        let told = self.changes.recv_timeout(Duration::from_secs(60));
        told.expect("a change");
    }

    /// Makes a change, and waits until autosave has written it by itself. The
    /// folder must exist.
    ///
    /// Autosave tells only about problems, so it is given one that then goes
    /// away: once that is told, the copy has been written.
    pub fn act_and_wait_for_copy(&mut self, action: Action) {
        set_mode(&self.folder, 0o555);
        self.act(action).wait_for_change();
        assert!(self.autosave.problem().is_some());
        set_mode(&self.folder, 0o755);
        self.wait_for_change();
        assert_eq!(self.autosave.problem(), None);
    }

    /// What a panic does. An app that is killed is tested in `crash.rs`.
    pub fn crash(self) {}

    pub fn quit(mut self) {
        self.autosave.finish();
    }
}

pub fn recovery_files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .filter(|path| path.extension().is_some_and(|end| end == "recovery"))
        .collect()
}

pub fn set_mode(folder: &Path, mode: u32) {
    fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
}
