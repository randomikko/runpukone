mod audio;
mod dialogs;
mod export;
mod files;
mod modal;
mod motion;
mod quit;
mod samples;
mod ui;

use std::path::PathBuf;

use eframe::egui;

fn main() -> eframe::Result {
    let recovery_folder = recovery_folder();
    // `Runpukone.app` has the same one. This is for running without it.
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../icon.png"))
        .expect("the icon is a PNG file");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(ui::WINDOW_SIZE)
            .with_min_inner_size(ui::WINDOW_SIZE)
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "Runpukone",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(&cc.egui_ctx, &recovery_folder)))),
    )
}

/// Where copies of unsaved work are kept. The environment variable is for
/// trying things out without touching the user's own.
fn recovery_folder() -> PathBuf {
    if let Some(folder) = std::env::var_os("RUNPUKONE_RECOVERY_FOLDER") {
        return folder.into();
    }
    let home = std::env::home_dir().unwrap_or_else(std::env::temp_dir);
    home.join("Library/Application Support/Runpukone/Recovery")
}
