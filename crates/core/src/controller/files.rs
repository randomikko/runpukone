//! Starting, opening and saving projects.

use std::io;
use std::path::Path;

use super::{Controller, FIRST_PATTERN};
use crate::demo;
use crate::messages::Command;
use crate::project::Project;
use crate::project_file::OpenError;

impl Controller {
    /// Starts an empty project, dropping any unsaved changes.
    pub fn new_project(&mut self) {
        self.replace_project(Project::default());
    }

    /// Starts from the demo beat, dropping any unsaved changes.
    pub fn load_demo(&mut self) {
        self.replace_project(demo::project());
    }

    /// Opens a project file, dropping any unsaved changes. If that fails,
    /// nothing changes.
    pub fn open(&mut self, path: &Path) -> Result<(), OpenError> {
        self.replace_project(Project::read(path)?);
        Ok(())
    }

    /// Goes on with work that was never saved, and so is unsaved from the start.
    pub(crate) fn restore(&mut self, project: Project) {
        self.replace_project(project);
        self.saved = None;
    }

    /// Saves the project as a file. If that fails, a file that was there
    /// before is still there as it was.
    pub fn save(&mut self, path: &Path) -> io::Result<()> {
        self.state.project.write(path)?;
        self.saved = Some(self.state.project.clone());
        Ok(())
    }

    /// Changes whenever another project is opened or started, so that something
    /// slow can tell whether it is still meant for this one.
    pub fn project_number(&self) -> u64 {
        self.project
    }

    /// Whether the project differs from the one last saved, opened or started.
    pub fn has_unsaved_changes(&self) -> bool {
        self.saved.as_ref() != Some(&self.state.project)
    }

    /// Starts over with another project. All ways to do that come through here.
    fn replace_project(&mut self, project: Project) {
        self.state.recording = false;
        self.history.set_taking(false, &self.state.project);
        self.set_project(project);
        // Undo doesn't reach back into the old one.
        self.history.clear(&self.state.project);
        self.saved = Some(self.state.project.clone());

        // The beat goes on, but with the new project's first pattern, whichever
        // one of the old project's was playing.
        self.project += 1;
        self.chosen = FIRST_PATTERN;
        for started in self.coming_steps.iter_mut().chain(&mut self.heard_step) {
            started.step.pattern = FIRST_PATTERN;
        }
        // Their steps were the old project's.
        self.heard_hits.clear();
        self.state.following = true;
        if self.state.playing {
            self.hear_pattern(FIRST_PATTERN);
        } else {
            self.show_pattern(FIRST_PATTERN);
        }
        self.changed_unseen.clear();
        self.send(Command::StartProject {
            project: self.project,
            pattern: FIRST_PATTERN,
        });
        self.send_batch();
    }
}
