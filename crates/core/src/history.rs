//! Undo and redo, by keeping whole copies of the project. It works by
//! comparing them, so it needs to know nothing about the kinds of edit.

use std::collections::VecDeque;

use crate::project::Project;

/// How many edits can be undone. More would only use up memory.
const LIMIT: usize = 1000;

pub(crate) struct History {
    /// What to go back to, latest last.
    past: VecDeque<Project>,
    /// What to go forward to, nearest last.
    future: Vec<Project>,
    /// The project as it was when the latest undo step was finished.
    settled: Project,
    /// Whether an edit made of several actions is under way.
    editing: bool,
    /// Whether a take is being recorded, which makes one undo step of
    /// everything done during it. Edits that begin and end meanwhile don't
    /// split it.
    taking: bool,
}

impl History {
    pub fn new(project: Project) -> Self {
        Self {
            past: VecDeque::new(),
            future: Vec::new(),
            settled: project,
            editing: false,
            taking: false,
        }
    }

    /// To be called after every action, with the project as it now is.
    pub fn follow(&mut self, project: &Project) {
        if !self.editing && !self.taking {
            self.settle(project);
        }
    }

    /// Says whether a take is being recorded. An edit that is under way when a
    /// take starts or ends is split in two there.
    pub fn set_taking(&mut self, taking: bool, project: &Project) {
        if taking != self.taking {
            self.settle(project);
            self.taking = taking;
        }
    }

    /// Starts an edit made of several actions. If the end of the one before was
    /// never reported, it ends here.
    pub fn begin(&mut self, project: &Project) {
        if !self.taking {
            self.settle(project);
        }
        self.editing = true;
    }

    pub fn end(&mut self, project: &Project) {
        if !self.taking {
            self.settle(project);
        }
        self.editing = false;
    }

    /// Takes the project as it is, and returns what it should become, if there
    /// is anything to undo. In the middle of an edit or a take, that is the part
    /// made so far, and the rest becomes a step of its own.
    pub fn undo(&mut self, project: &Project) -> Option<Project> {
        self.settle(project);
        let before = self.past.pop_back()?;
        let after = std::mem::replace(&mut self.settled, before.clone());
        self.future.push(after);
        Some(before)
    }

    /// The opposite of [`Self::undo`].
    pub fn redo(&mut self, project: &Project) -> Option<Project> {
        self.settle(project);
        let after = self.future.pop()?;
        let before = std::mem::replace(&mut self.settled, after.clone());
        self.past.push_back(before);
        Some(after)
    }

    /// Forgets everything that could be undone or redone.
    pub fn clear(&mut self, project: &Project) {
        self.past.clear();
        self.future.clear();
        self.settled = project.clone();
    }

    /// Makes an undo step of whatever has changed since the last one.
    fn settle(&mut self, project: &Project) {
        if *project != self.settled {
            let before = std::mem::replace(&mut self.settled, project.clone());
            self.past.push_back(before);
            if self.past.len() > LIMIT {
                self.past.pop_front();
            }
            self.future.clear();
        }
    }
}
