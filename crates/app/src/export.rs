//! Asks what to export, shows how far it is, and tells how it went. The core
//! does the exporting.

use std::path::Path;
use std::task::Poll;
use std::time::Duration;

use eframe::egui::{self, DragValue, Key, Modifiers, ProgressBar, RichText, Ui, vec2};
use runpukone_core::{
    Controller, EXPORT_BARS_RANGE, Export, ExportSettings, Exported, PATTERNS, SampleFormat,
    WhichFiles,
};

use crate::dialogs::{self, Choice};
use crate::files::Files;
use crate::ui::look::{ACCENT, ACCENT_DIM, LIGHT, PANEL, TEXT_DIM, strong};

/// The buttons fit in a row of this height.
const BUTTON_HEIGHT: f32 = 28.0;

#[derive(Default)]
pub struct Exporter {
    /// The latest choices. All but the pattern are kept for the next time.
    settings: ExportSettings,
    /// Whether the choices are being made.
    choosing: bool,
    /// An open dialog for choosing a folder.
    dialog: Option<Choice>,
    /// The export under way, and what it is called.
    running: Option<(Export, String)>,
}

impl Exporter {
    /// Whether the choices or the dialog are in front and the keys belong to
    /// them.
    pub fn is_asking(&self) -> bool {
        self.choosing || self.dialog.is_some()
    }

    /// A button that opens the choices, or how far the export is and a button to
    /// cancel it. Laid out from right to left.
    pub fn show_button(&mut self, ui: &mut Ui, controller: &Controller) {
        let Some((export, what)) = &self.running else {
            let button = egui::Button::new("Export…").min_size(vec2(72.0, BUTTON_HEIGHT));
            if ui.add(button).clicked() {
                // The one on the grid, which is the one that the user is looking
                // at, whichever is playing.
                self.settings.pattern = controller.state().pattern;
                self.choosing = true;
                ui.ctx().request_repaint();
            }
            return;
        };
        let button = egui::Button::new("Cancel").min_size(vec2(56.0, BUTTON_HEIGHT));
        if ui.add(button).on_hover_text("Cancel the export").clicked() {
            export.cancel();
        }
        let done = export.percent() as f32 / 100.0;
        let bar = ProgressBar::new(done)
            .desired_width(110.0)
            .corner_radius(4.0)
            .fill(ACCENT_DIM)
            .text(RichText::new("Exporting").color(LIGHT));
        ui.add(bar).on_hover_text(format!("Exporting {what}"));
    }

    /// Starts the export once a folder has been chosen.
    pub fn follow_dialog(&mut self, controller: &Controller, files: &Files, ctx: &egui::Context) {
        let Some(choice) = &mut self.dialog else {
            return;
        };
        if let Poll::Ready(folder) = dialogs::poll(choice, ctx) {
            self.dialog = None;
            match folder {
                Some(folder) => self.start(controller, files, &folder, ctx),
                // Back to the choices.
                None => self.choosing = true,
            }
        }
    }

    fn start(
        &mut self,
        controller: &Controller,
        files: &Files,
        folder: &Path,
        ctx: &egui::Context,
    ) {
        let project = controller.state().project.clone();
        let repaint = ctx.clone();
        let export = Export::start(project, self.settings, &files.name(), folder, move || {
            repaint.request_repaint();
        });
        let what = format!("pattern {}", self.settings.pattern + 1);
        self.running = Some((export, what));
    }

    /// Tells how the export went, once it is over: with a message if there is
    /// something that the user has to know, or else with the text returned.
    pub fn take_news(&mut self, files: &mut Files) -> Option<String> {
        if self.is_asking() || files.is_asking() {
            // It waits for its turn.
            return None;
        }
        let (export, what) = self.running.as_mut()?;
        let result = export.take_result()?;
        let what = std::mem::take(what);
        self.running = None;
        match result {
            Ok(exported) => {
                let name = exported.path.file_name().unwrap_or_default();
                let title = format!("Exported “{}”", name.to_string_lossy());
                match remarks(&exported) {
                    None => return Some(title),
                    Some(remarks) => files.tell(title, remarks),
                }
            }
            Err(runpukone_core::ExportError::Cancelled) => {
                return Some("The export was cancelled".into());
            }
            Err(error) => {
                let details = format!("{error}\nNo files were made.");
                files.tell(format!("Can't export {what}"), details);
            }
        }
        None
    }

    /// To be called when the app is quitting. An export under way is cancelled,
    /// and what there is of it is deleted.
    pub fn finish(&mut self) {
        self.running = None;
    }

    /// Shows the choices, if they are being made.
    pub fn show_choices(
        &mut self,
        controller: &Controller,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        if !self.choosing {
            return;
        }
        // A list that is open, or a number being typed, gets the keys first.
        let keys_are_free =
            !egui::Popup::is_any_open(ctx) && ctx.memory(|memory| memory.focused().is_none());
        let pressed =
            |key| keys_are_free && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        let tempo = controller.state().project.tempo;
        let fits = self.settings.check_length(tempo);
        let mut go_on = pressed(Key::Enter) && fits.is_ok();
        let mut cancel = pressed(Key::Escape);
        egui::Modal::new(egui::Id::unique("export"))
            .frame(egui::Frame::popup(&ctx.global_style()).inner_margin(20.0))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                let title = format!("Export pattern {}", self.settings.pattern + 1);
                ui.label(RichText::new(title).font(strong(16.0)).color(LIGHT));
                ui.add_space(8.0);
                self.choices(ui, tempo);
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    let label = RichText::new("Choose folder…").color(PANEL);
                    let button = egui::Button::new(label).fill(ACCENT);
                    let button = button.min_size(vec2(88.0, 28.0));
                    go_on |= ui.add_enabled(fits.is_ok(), button).clicked();
                    let button = egui::Button::new("Cancel").min_size(vec2(88.0, 28.0));
                    cancel |= ui.add(button).clicked();
                });
            });
        if go_on {
            self.dialog = Some(dialogs::folder_for_export(frame));
        }
        if go_on || cancel {
            self.choosing = false;
            ctx.request_repaint();
        }
    }

    fn choices(&mut self, ui: &mut Ui, tempo: f64) {
        let length = shown_length(self.settings.length(tempo));
        let ExportSettings {
            pattern,
            bars,
            files,
            format,
        } = &mut self.settings;
        egui::Grid::new("export choices")
            .num_columns(2)
            .spacing(vec2(16.0, 10.0))
            .show(ui, |ui| {
                ui.label("Pattern");
                egui::ComboBox::from_id_salt("export pattern")
                    .width(72.0)
                    .height(f32::INFINITY)
                    .selected_text((*pattern + 1).to_string())
                    .show_ui(ui, |ui| {
                        for choice in 0..PATTERNS {
                            ui.selectable_value(pattern, choice, (choice + 1).to_string());
                        }
                    });
                ui.end_row();

                ui.label("Bars");
                let value = DragValue::new(bars).range(EXPORT_BARS_RANGE).speed(0.1);
                ui.horizontal(|ui| {
                    ui.add_sized([72.0, 24.0], value);
                    ui.label(RichText::new(length).color(TEXT_DIM));
                });
                ui.end_row();

                ui.label("Files");
                ui.horizontal(|ui| {
                    ui.radio_value(files, WhichFiles::Mix, "Stereo mix");
                    ui.radio_value(files, WhichFiles::Tracks, "Separate tracks");
                });
                ui.end_row();

                ui.label("Format");
                ui.horizontal(|ui| {
                    ui.radio_value(format, SampleFormat::Int24, "24-bit");
                    ui.radio_value(format, SampleFormat::Float32, "32-bit float");
                });
                ui.end_row();
            });
        ui.add_space(8.0);
        let details = match (*files, *format) {
            (WhichFiles::Mix, _) => {
                "One WAV file at 48 kHz, with all effects. The sound rings out after the last bar."
            }
            (WhichFiles::Tracks, SampleFormat::Float32) => {
                "A folder with a WAV file at 48 kHz for each track that plays, all of the same \
                 length. They have level and pan, but no reverb, delay, drive or limiter."
            }
            (WhichFiles::Tracks, SampleFormat::Int24) => {
                "A folder with a WAV file at 48 kHz for each track that plays, all of the same \
                 length. They have level and pan, but no reverb, delay, drive or limiter. If one \
                 is too loud for 24-bit, all are turned down by the same amount."
            }
        };
        // As high as the longest one needs, so that nothing moves from under the
        // pointer when another is chosen.
        let size = vec2(ui.available_width(), 66.0);
        let layout = egui::Layout::top_down(egui::Align::Min);
        ui.allocate_ui_with_layout(size, layout, |ui| {
            ui.set_min_height(size.y);
            match self.settings.check_length(tempo) {
                Ok(()) => ui.label(details),
                Err(problem) => ui.colored_label(ACCENT, problem.to_string()),
            };
        });
    }
}

/// In whole seconds, such as "1 h 2 min 3 s".
fn shown_length(length: Duration) -> String {
    let seconds = length.as_secs_f64().round() as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds} s"),
        (0, _) => format!("{minutes} min {seconds} s"),
        _ => format!("{hours} h {minutes} min {seconds} s"),
    }
}

/// What the user has to know about an export that went well.
fn remarks(exported: &Exported) -> Option<String> {
    let mut remarks = Vec::new();
    if exported.turned_down > 0.0 {
        remarks.push(format!(
            "All tracks were turned down by {:.1} dB, because the loudest didn't fit in 24-bit. \
             Their balance is the same. 32-bit float would keep them as loud as they are.",
            exported.turned_down
        ));
    }
    if exported.faded_out {
        remarks.push("The echoes went on for so long that they were faded out.".into());
    }
    (!remarks.is_empty()).then(|| remarks.join("\n"))
}
