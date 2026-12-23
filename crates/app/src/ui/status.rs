//! What the app says without being asked: what is going on above the grid, and
//! problems and help at the bottom.

use std::time::Duration;

use eframe::egui::{self, Align, Align2, Label, RichText, Sense, Ui, vec2};
use runpukone_core::Action;

use super::App;
use super::look::{ACCENT, LIGHT, PANEL, TEXT, TEXT_DIM, strong};

/// The height of [`App::footer`].
pub(super) const FOOTER_HEIGHT: f32 = 36.0;

const HELP: [&str; 2] = [
    "Space plays and stops. A S D F G H J K play the voices, with Shift for an accent. \
     1–8 select a track.",
    "Click a step to turn it on or off, and drag it up or down to set its value. Drag knobs too, \
     and double-click one to reset it.",
];

/// Tells about something that can't be seen on the grid.
pub(super) struct Notice {
    text: String,
    /// When to stop showing it, in egui's time.
    until: f64,
}

impl App {
    /// Says what recording does, and what is playing or comes next if that isn't
    /// on the grid. Then shows how far a kit is, and the notice, if there is one.
    pub(super) fn show_status(&mut self, ui: &mut Ui) {
        let state = self.controller.state();
        match state.playing_pattern {
            None if state.recording => {
                ui.colored_label(ACCENT, "Recording starts when you press Play");
            }
            Some(playing) if playing != state.pattern => {
                let number = playing + 1;
                if state.recording {
                    ui.colored_label(ACCENT, format!("Recording goes to pattern {number}"));
                } else {
                    ui.label(format!("Pattern {number} is playing"));
                }
            }
            Some(_) if state.recording => {
                ui.colored_label(ACCENT, "Recording what you play");
            }
            _ => {}
        }
        if let Some(queued) = state.queued {
            // Not "from the next bar": with a long latency, a bar that is still to
            // be heard may have been rendered already.
            ui.label(format!("Pattern {} plays next", queued + 1));
        }
        if let Some(progress) = self.kits.progress() {
            ui.label(progress);
            if ui.button("Cancel").clicked() {
                self.kits.cancel();
            }
        }
        self.show_notice(ui);
    }

    /// Shows a text above the grid for a while.
    pub(super) fn notify(&mut self, ui: &Ui, text: String) {
        const SECONDS: f64 = 5.0;
        self.notice = Some(Notice {
            text,
            until: ui.input(|input| input.time) + SECONDS,
        });
        ui.ctx().request_repaint();
    }

    fn show_notice(&mut self, ui: &mut Ui) {
        let now = ui.input(|input| input.time);
        self.notice.take_if(|notice| notice.until <= now);
        if let Some(notice) = &self.notice {
            // Cut short if need be. Hovering shows all of it.
            ui.add(Label::new(RichText::new(&notice.text).color(LIGHT)).truncate());
            let left = Duration::from_secs_f64(notice.until - now);
            ui.ctx().request_repaint_after(left);
        }
    }

    /// Undoes or redoes, and says so if that changed a pattern that isn't shown.
    pub(super) fn undo_or_redo(&mut self, ui: &Ui, action: Action) {
        self.controller.apply(action);
        self.notice = None;
        let changed = self.controller.take_changed_unseen();
        if changed.is_empty() {
            return;
        }
        let what = match action {
            Action::Redo => "Redo",
            _ => "Undo",
        };
        let numbers: Vec<_> = changed.iter().map(|i| (i + 1).to_string()).collect();
        let text = format!("{what} changed pattern {}", numbers.join(", "));
        self.notify(ui, text);
    }

    /// Two lines: a problem on each, or help where there is none.
    pub(super) fn footer(&self, ui: &mut Ui) {
        let problems = [self.output.problem(), self.files.autosave_problem()];
        let mut problems = problems.into_iter().flatten();
        let mut help = HELP.into_iter();
        let dropouts = self.output.dropouts();
        for line in 0..2 {
            let right = egui::Layout::right_to_left(Align::Center);
            let size = vec2(ui.available_width(), FOOTER_HEIGHT / 2.0);
            ui.allocate_ui_with_layout(size, right, |ui| {
                if line == 0 && dropouts > 0 {
                    let text = RichText::new(format!("Dropouts: {dropouts}")).color(TEXT);
                    ui.label(text).on_hover_text(
                        "How many times the system has reported that audio arrived late, \
                         which can be heard as a click or a gap.",
                    );
                }
                let left = egui::Layout::left_to_right(Align::Center);
                ui.with_layout(left, |ui| {
                    let text = match problems.next() {
                        Some(problem) => {
                            draw_warning(ui);
                            RichText::new(problem).color(ACCENT)
                        }
                        None => RichText::new(help.next().unwrap_or_default()).color(TEXT_DIM),
                    };
                    // Cut short if need be. Hovering shows all of it.
                    ui.add(Label::new(text.size(12.0)).truncate());
                });
            });
        }
    }
}

/// An exclamation mark on a disc.
fn draw_warning(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 7.0, ACCENT);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "!",
        strong(11.0),
        PANEL,
    );
}
