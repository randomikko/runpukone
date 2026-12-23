//! The recovery files of every copy of the app that is running or has crashed.
//!
//! Each copy has a numbered slot in the same folder: a recovery file, and a
//! lock file that is held for as long as the copy runs. The system lets go
//! of the lock however the copy ends, so a recovery file that nobody holds was
//! left by a crash. Lock files stay, because deleting one that another copy is
//! just opening would let two copies hold the same slot.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::project::Project;
use crate::project_file::{self, OpenError};

const EXTENSION: &str = "recovery";

/// Unsaved work.
#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    pub project: Project,
    /// The user's own file, if the project has one.
    pub path: Option<PathBuf>,
}

/// Work that a crash has left.
pub struct Leftover {
    pub work: Work,
    /// Whether the user's own file has been saved after this work was copied.
    pub outdated: bool,
    pub(crate) slot: Slot,
}

#[derive(Serialize, Deserialize)]
struct Contents {
    path: Option<String>,
    /// The same as in a project file.
    project: serde_json::Value,
}

pub(crate) struct Slot {
    file: PathBuf,
    /// Held for as long as it is open.
    _lock: File,
}

impl Slot {
    /// A slot that is free and has no work in it.
    pub fn claim(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let mut number = 1;
        loop {
            // Looks before locking too, so as not to hide work, even for a
            // moment, from a copy that is just starting.
            if !file(folder, number).try_exists()?
                && let Some(slot) = Self::lock(folder, number)?
                && !slot.file.try_exists()?
            {
                return Ok(slot);
            }
            number += 1;
        }
    }

    /// `None` if another copy of the app has it.
    fn lock(folder: &Path, number: u32) -> io::Result<Option<Self>> {
        let file = file(folder, number);
        let lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(file.with_extension("lock"))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self { file, _lock: lock })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    pub fn write(&self, work: &Work) -> io::Result<()> {
        let contents = Contents {
            path: work
                .path
                .as_ref()
                .and_then(|path| path.to_str())
                .map(Into::into),
            project: serde_json::from_slice(&work.project.to_json())?,
        };
        project_file::replace(&self.file, &serde_json::to_vec_pretty(&contents)?)
    }

    pub fn remove(&self) -> io::Result<()> {
        match fs::remove_file(&self.file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn read(&self) -> Result<Work, OpenError> {
        let json = fs::read(&self.file).map_err(OpenError::Unreadable)?;
        let Contents { path, project } = serde_json::from_slice(&json)?;
        Ok(Work {
            project: Project::from_json(&serde_json::to_vec(&project)?)?,
            path: path.map(Into::into),
        })
    }

    /// Moves a file that can't be used out of the way, and says where it is.
    fn set_aside(&self) -> io::Result<PathBuf> {
        let aside = self.file.with_extension("damaged");
        fs::rename(&self.file, &aside)?;
        Ok(aside)
    }
}

/// The latest work that a crash has left in the folder, and why some of it
/// can't be used, if that is so.
pub(crate) fn find(folder: &Path) -> (Option<Leftover>, Option<String>) {
    let mut latest: Option<(SystemTime, Leftover)> = None;
    let mut lost = None;
    for number in numbers(folder) {
        // Held by a copy that is running, or impossible to lock.
        let Ok(Some(slot)) = Slot::lock(folder, number) else {
            continue;
        };
        // Gone if its copy has just quit.
        let Some(copied) = modified(&slot.file) else {
            continue;
        };
        match slot.read() {
            Ok(work) => {
                let own = work.path.as_deref();
                let saved = own.and_then(|path| Project::read(path).ok());
                if saved.as_ref() == Some(&work.project) {
                    // The crash came just after a save.
                    let _ = slot.remove();
                } else if latest.as_ref().is_none_or(|(time, _)| copied > *time) {
                    let outdated = own.and_then(modified).is_some_and(|saved| saved > copied);
                    let leftover = Leftover {
                        work,
                        outdated,
                        slot,
                    };
                    latest = Some((copied, leftover));
                }
            }
            // It waits for the version that wrote it.
            Err(OpenError::Newer) => {}
            Err(error) => {
                if let Ok(aside) = slot.set_aside() {
                    lost = Some(format!("{error}\nIt has been kept as {}", aside.display()));
                }
            }
        }
    }
    (latest.map(|(_, leftover)| leftover), lost)
}

/// The slots that have a recovery file.
fn numbers(folder: &Path) -> Vec<u32> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let number = |path: PathBuf| {
        let number = path.file_stem()?.to_str()?.parse().ok()?;
        (path == file(folder, number)).then_some(number)
    };
    entries
        .filter_map(|entry| number(entry.ok()?.path()))
        .collect()
}

fn file(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.{EXTENSION}"))
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}
