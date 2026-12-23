//! The Mac's own dialogs for choosing files. They open as sheets on the window,
//! which goes on drawing behind them.

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{self, Poll, Wake, Waker};

use eframe::egui;
use rfd::AsyncFileDialog;

const EXTENSION: &str = "runpukone";

/// The file that the user chooses, or `None` if they cancel.
pub type Choice = Pin<Box<dyn Future<Output = Option<PathBuf>>>>;

pub fn file_to_open(frame: &eframe::Frame) -> Choice {
    let choice = dialog(frame).pick_file();
    Box::pin(async { Some(choice.await?.path().to_owned()) })
}

/// Asks before replacing a file that exists.
pub fn file_to_save(frame: &eframe::Frame, name: &str) -> Choice {
    let name = format!("{name}.{EXTENSION}");
    let choice = dialog(frame).set_file_name(name).save_file();
    Box::pin(async { Some(choice.await?.path().to_owned()) })
}

pub fn sample_to_load(frame: &eframe::Frame) -> Choice {
    let dialog = AsyncFileDialog::new().set_parent(frame);
    let choice = dialog.add_filter("WAV file", &["wav", "wave"]).pick_file();
    Box::pin(async { Some(choice.await?.path().to_owned()) })
}

/// Asks for a folder to put exported files in. A new one can be made there.
pub fn folder_for_export(frame: &eframe::Frame) -> Choice {
    let dialog = AsyncFileDialog::new().set_parent(frame);
    let choice = dialog.set_title("Export").pick_folder();
    Box::pin(async { Some(choice.await?.path().to_owned()) })
}

/// Looks whether a dialog has been answered. If not, the interface is drawn
/// again when it has.
pub fn poll(choice: &mut Choice, ctx: &egui::Context) -> Poll<Option<PathBuf>> {
    let waker = Waker::from(Arc::new(Repaint(ctx.clone())));
    let mut task = task::Context::from_waker(&waker);
    choice.as_mut().poll(&mut task)
}

struct Repaint(egui::Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }
}

fn dialog(frame: &eframe::Frame) -> AsyncFileDialog {
    AsyncFileDialog::new()
        .add_filter("Runpukone project", &[EXTENSION])
        .set_parent(frame)
}
