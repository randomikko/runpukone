//! The Mac's own dialogs for choosing files. They open as sheets on the window,
//! which goes on drawing behind them.

use std::path::PathBuf;
use std::pin::Pin;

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

fn dialog(frame: &eframe::Frame) -> AsyncFileDialog {
    AsyncFileDialog::new()
        .add_filter("Runpukone project", &[EXTENSION])
        .set_parent(frame)
}
