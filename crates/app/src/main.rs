mod audio;
mod dialogs;
mod files;
mod quit;
mod ui;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(ui::WINDOW_SIZE)
            .with_min_inner_size(ui::WINDOW_SIZE),
        ..Default::default()
    };
    eframe::run_native(
        "Runpukone",
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(&cc.egui_ctx)))),
    )
}
