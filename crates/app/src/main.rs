// Without this, Windows would open a console beside the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod dialogs;
mod export;
mod files;
mod kits;
mod modal;
mod platform;
mod samples;
mod ui;

use std::path::PathBuf;

use eframe::egui;

fn main() -> eframe::Result {
    let recovery_folder = recovery_folder();
    // The Mac app has the same one. This is for Windows, and for running without
    // the app.
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../icon.png"))
        .expect("the icon is a PNG file");
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(ui::WINDOW_SIZE)
            .with_min_inner_size(ui::WINDOW_SIZE)
            .with_icon(icon),
        ..Default::default()
    };
    platform::choose_graphics(&mut options);
    eframe::run_native(
        "Runpukone",
        options,
        Box::new(move |cc| {
            platform::move_smoothly(cc);
            Ok(Box::new(ui::App::new(&cc.egui_ctx, &recovery_folder)))
        }),
    )
}

/// Where copies of unsaved work are kept. The environment variable is for
/// trying things out without touching the user's own.
fn recovery_folder() -> PathBuf {
    if let Some(folder) = std::env::var_os("RUNPUKONE_RECOVERY_FOLDER") {
        return folder.into();
    }
    platform::data_folder().join("Runpukone").join("Recovery")
}
