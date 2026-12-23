//! Loads samples: from a dialog, or from files dropped on the window. Runpukone
//! comes with none, so this also knows where to find some.

use std::path::Path;
use std::task::Poll;

use eframe::egui::{Pos2, pos2};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use runpukone_core::{Action, Controller};

use crate::dialogs::{self, Choice};
use crate::files::{Files, Surroundings};

/// Somewhere to get samples from. They are the user's to download: the app only
/// opens the page.
pub struct Library {
    pub name: &'static str,
    pub about: &'static str,
    pub url: &'static str,
}

/// All of them in the public domain (CC0). The README has the same list.
pub const LIBRARIES: [Library; 2] = [
    Library {
        name: "Stargate sample pack",
        about: "Drums of all kinds, 188 MB. Free for any use (CC0).",
        url: "https://github.com/stargatedaw/stargate-sample-pack",
    },
    Library {
        name: "VCSL",
        about: "Acoustic drums and much more, 3.9 GB, but you can also download \
                single files. Free for any use (CC0).",
        url: "https://github.com/sgossner/VCSL",
    },
];

#[derive(Default)]
pub struct SampleLoader {
    /// The track that a file is about to be asked for.
    wanted: Option<usize>,
    /// An open dialog, and the track that its answer is for.
    dialog: Option<(Choice, usize)>,
}

impl SampleLoader {
    /// Whether the dialog is in front and the keys belong to it.
    pub fn is_asking(&self) -> bool {
        self.wanted.is_some() || self.dialog.is_some()
    }

    /// Asks for a file for a track, once [`Self::open_dialog`] is called.
    pub fn ask_for(&mut self, track: usize) {
        self.wanted = Some(track);
    }

    pub fn open_dialog(&mut self, frame: &eframe::Frame) {
        if let Some(track) = self.wanted.take() {
            self.dialog = Some((dialogs::sample_to_load(frame), track));
        }
    }

    /// Loads the sample once a file has been chosen.
    pub fn follow_dialog(&mut self, files: &mut Files, around: &mut Surroundings) {
        let Some((choice, track)) = &mut self.dialog else {
            return;
        };
        let track = *track;
        if let Poll::Ready(path) = dialogs::poll(choice, around.ctx) {
            self.dialog = None;
            if let Some(path) = path {
                load(around.controller, files, track, &path);
            }
        }
    }
}

/// Loads a sample and plays it, or says why it can't be loaded.
pub fn load(controller: &mut Controller, files: &mut Files, track: usize, path: &Path) {
    match controller.load_sample(track, path) {
        // While recording, it would end up in the pattern.
        Ok(()) if controller.state().recording => {}
        Ok(()) => controller.apply(Action::PlayVoice { track }),
        Err(error) => {
            let name = path.file_name().unwrap_or(path.as_os_str());
            let title = format!("“{}” can't be loaded", name.to_string_lossy());
            files.tell(title, error.to_string());
        }
    }
}

/// Where the pointer is in the window, in points. Asked from the Mac, because
/// egui isn't told while files are being dragged from another app.
pub fn pointer() -> Option<Pos2> {
    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    let mut windows = app.windows().into_iter();
    let window = windows.find(|window| window.isVisible() && window.canBecomeMainWindow())?;
    let height = window.contentView()?.frame().size.height;
    // Counted from the bottom.
    let at = window.mouseLocationOutsideOfEventStream();
    Some(pos2(at.x as f32, (height - at.y) as f32))
}
