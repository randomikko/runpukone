//! Keeps a copy of unsaved work, so that a crash doesn't lose it.
//!
//! The copy goes to a recovery file, never to the user's own file. It is there
//! only while there are unsaved changes, so one that is found at launch was
//! left by a crash. Files are written on a thread of their own, because that
//! can take longer than the interface may wait.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::controller::Controller;
use crate::recovery::{self, Leftover, Slot, Work};

pub struct Autosave {
    folder: PathBuf,
    leftover: Option<Leftover>,
    lost: Option<String>,
    /// What the thread was last asked to keep.
    latest: Option<Work>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    task: Mutex<Task>,
    changed: Condvar,
    /// Why the latest copy couldn't be written, if it couldn't.
    problem: Mutex<Option<String>>,
}

/// What the thread should do. Only the latest matters.
#[derive(Default)]
struct Task {
    /// What the recovery file should hold. With `None` there should be no file.
    work: Option<Work>,
    /// A recovery file to go on with, in place of the one used so far.
    adopted: Option<Slot>,
    closing: bool,
}

impl Autosave {
    /// Looks for work left by a crash in `folder`, where recovery files are
    /// kept. Nothing can go wrong here that would stop the app from starting.
    ///
    /// `interval` is the shortest time between two copies, and between two tries
    /// if one can't be written. The first change after a save is copied at once.
    /// `on_change` is called when [`Self::problem`] may have changed.
    pub fn start(folder: &Path, interval: Duration, on_change: impl Fn() + Send + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let writer = Writer {
            folder: folder.to_owned(),
            slot: None,
            shared: shared.clone(),
            interval,
            on_change,
        };
        let (leftover, lost) = recovery::find(folder);
        Self {
            folder: folder.to_owned(),
            leftover,
            lost,
            latest: None,
            shared,
            thread: Some(thread::spawn(move || writer.run())),
        }
    }

    /// The latest work that a crash has left, until something is done with it.
    pub fn leftover(&self) -> Option<&Leftover> {
        self.leftover.as_ref()
    }

    /// Goes on with the work that was left, and returns the user's own file, if
    /// the work has one. That file is as it was, so the work counts as unsaved.
    pub fn restore(&mut self, controller: &mut Controller) -> Option<PathBuf> {
        let Leftover { work, slot, .. } = self.leftover.take()?;
        controller.restore(work.project.clone());
        let path = work.path.clone();
        self.latest = Some(work.clone());
        // The same file goes on being used, so there is always a copy.
        self.ask(|task| {
            task.work = Some(work);
            task.adopted = Some(slot);
        });
        path
    }

    /// Deletes the work that was left. There may be more, from another copy of
    /// the app.
    pub fn discard(&mut self) {
        if let Some(leftover) = self.leftover.take() {
            // If this fails, the worst that happens is another offer.
            let _ = leftover.slot.remove();
            drop(leftover);
            let (leftover, lost) = recovery::find(&self.folder);
            self.leftover = leftover;
            self.lost = self.lost.take().or(lost);
        }
    }

    /// Leaves the work where it is, to be offered at the next launch.
    pub fn postpone(&mut self) {
        self.leftover = None;
    }

    /// Why some of the work left by a crash can't be offered, the first time
    /// this is asked.
    pub fn take_lost(&mut self) -> Option<String> {
        self.lost.take()
    }

    /// Why unsaved work isn't safe at the moment, if it isn't.
    pub fn problem(&self) -> Option<String> {
        self.shared.problem.lock().unwrap().clone()
    }

    /// To be called after anything that may have changed the project, saved it
    /// or replaced it. `path` is the user's own file, if the project has one.
    pub fn follow(&mut self, controller: &Controller, path: Option<&Path>) {
        let project = &controller.state().project;
        let unsaved = controller.has_unsaved_changes();
        let known = match &self.latest {
            Some(work) => unsaved && work.project == *project && work.path.as_deref() == path,
            None => !unsaved,
        };
        if !known {
            self.latest = unsaved.then(|| Work {
                project: project.clone(),
                path: path.map(Path::to_owned),
            });
            let work = self.latest.clone();
            self.ask(|task| task.work = work);
        }
    }

    /// To be called when the user quits. Whatever is unsaved by then is meant
    /// to be lost. Dropping without this keeps it, as after a crash.
    pub fn finish(&mut self) {
        self.ask(|task| task.work = None);
        self.close();
    }

    fn ask(&self, change: impl FnOnce(&mut Task)) {
        change(&mut self.shared.task.lock().unwrap());
        self.shared.changed.notify_one();
    }

    /// Waits until the thread has done what it was last asked to do.
    fn close(&mut self) {
        self.ask(|task| task.closing = true);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Autosave {
    fn drop(&mut self) {
        self.close();
    }
}

/// Keeps the recovery file up to date, on its own thread.
struct Writer<F> {
    folder: PathBuf,
    /// This copy of the app's recovery file, once it has needed one.
    slot: Option<Slot>,
    shared: Arc<Shared>,
    interval: Duration,
    on_change: F,
}

impl<F: Fn()> Writer<F> {
    fn run(mut self) {
        let shared = self.shared.clone();
        // What the recovery file holds. After a failure, that isn't known.
        let mut written: Option<Option<Work>> = Some(None);
        let mut wait_until = Instant::now();
        loop {
            let mut task = shared.task.lock().unwrap();
            while task.adopted.is_none() && written.as_ref() == Some(&task.work) {
                if task.closing {
                    return;
                }
                task = shared.changed.wait(task).unwrap();
            }
            // Deleting the copy of work that has been saved doesn't wait, or a
            // crash would bring back something older than the user's file.
            while (task.work.is_some() || written.is_none()) && !task.closing {
                let left = wait_until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                task = shared.changed.wait_timeout(task, left).unwrap().0;
            }
            let (work, adopted, closing) = (task.work.clone(), task.adopted.take(), task.closing);
            // Never held while files are touched, because the interface uses it.
            drop(task);

            let result = self.keep(work.as_ref(), adopted);
            wait_until = Instant::now() + self.interval;
            written = result.is_ok().then_some(work);
            self.report(result.err().map(|error| error.to_string()));
            if closing {
                return;
            }
        }
    }

    fn keep(&mut self, work: Option<&Work>, adopted: Option<Slot>) -> io::Result<()> {
        if let Some(adopted) = adopted
            && let Some(old) = self.slot.replace(adopted)
        {
            let _ = old.remove();
        }
        match (work, &self.slot) {
            (Some(work), Some(slot)) => slot.write(work),
            (Some(work), None) => self.slot.insert(Slot::claim(&self.folder)?).write(work),
            (None, Some(slot)) => slot.remove(),
            (None, None) => Ok(()),
        }
    }

    fn report(&self, problem: Option<String>) {
        let mut shown = self.shared.problem.lock().unwrap();
        if *shown != problem {
            *shown = problem;
            drop(shown);
            (self.on_change)();
        }
    }
}
