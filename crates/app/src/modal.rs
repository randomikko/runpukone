//! How a question on top of the window looks.

use eframe::egui::{self, Button, RichText, Ui, vec2};

use crate::ui::look::{ACCENT, LIGHT, PANEL, strong};

/// Shows a title with `contents` below it. `id` tells modals apart.
pub fn show(ctx: &egui::Context, id: &str, title: String, contents: impl FnOnce(&mut Ui)) {
    egui::Modal::new(egui::Id::unique(id))
        .frame(egui::Frame::popup(&ctx.global_style()).inner_margin(20.0))
        .show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(title).font(strong(16.0)).color(LIGHT));
            ui.add_space(8.0);
            contents(ui);
        });
}

/// One of the buttons at the bottom. The `main` one is what Return is for.
pub fn button(label: &str, main: bool) -> Button<'_> {
    let button = if main {
        Button::new(RichText::new(label).color(PANEL)).fill(ACCENT)
    } else {
        Button::new(label)
    };
    button.min_size(vec2(88.0, 28.0))
}
