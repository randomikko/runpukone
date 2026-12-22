//! The top row: playing, recording, tempo and swing, and what concerns the
//! project as a whole.

use eframe::egui::{
    self, Align, Align2, Button, DragValue, FontId, Key, KeyboardShortcut, Modifiers, RichText,
    Role, Sense, Stroke, Ui, WidgetInfo, containers::menu::MenuButton, vec2,
};
use runpukone_core::{Action, SWING_RANGE, TEMPO_RANGE};

use super::App;
use super::keys::{FILE_COMMANDS, MenuChoice};
use super::look::{
    ACCENT, CORNERS, GAP, Lit, PANEL, TEXT, TEXT_DIM, draw_button, draw_focus, triangle,
};

const HEIGHT: f32 = 36.0;

impl App {
    pub(super) fn transport(&mut self, ui: &mut Ui) -> Option<MenuChoice> {
        let left = egui::Layout::left_to_right(Align::Center);
        let size = vec2(ui.available_width(), HEIGHT);
        ui.allocate_ui_with_layout(size, left, |ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            self.play_button(ui);
            self.record_button(ui);
            ui.add_space(16.0);
            let tempo = self.controller.state().project.tempo;
            if let Some(tempo) = turn_tempo(ui, tempo) {
                self.controller.apply(Action::SetTempo(tempo));
            }
            ui.add_space(24.0);
            let mut swing = self.controller.state().project.swing;
            let slider = egui::Slider::new(&mut swing, SWING_RANGE)
                .text("Swing")
                .suffix("%")
                .step_by(1.0)
                .fixed_decimals(0);
            if labelled_slider(ui, 172.0, 46.0, slider).changed() {
                self.controller.apply(Action::SetSwing(swing));
            }
            let right = egui::Layout::right_to_left(Align::Center);
            ui.with_layout(right, |ui| {
                self.exporter.show_button(ui, &self.controller);
                file_menu(ui)
            })
            .inner
        })
        .inner
    }

    fn play_button(&mut self, ui: &mut Ui) {
        let playing = self.controller.state().playing;
        let label = if playing { "Stop" } else { "Play" };
        let (rect, response) = ui.allocate_exact_size(vec2(92.0, HEIGHT), Sense::click());
        if response.clicked() {
            self.toggle_play();
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        let (fill, color) = Lit::Off.colors(&response);
        let painter = ui.painter();
        painter.rect_filled(rect, CORNERS, fill);
        let icon = rect.left_center() + vec2(24.0, 0.0);
        if playing {
            painter.rect_filled(
                egui::Rect::from_center_size(icon, vec2(11.0, 11.0)),
                1.0,
                color,
            );
        } else {
            let shape = triangle(icon, 13.0);
            painter.add(egui::Shape::convex_polygon(shape, color, Stroke::NONE));
        }
        let text = rect.left_center() + vec2(40.0, 0.0);
        let font = FontId::proportional(14.0);
        painter.text(text, Align2::LEFT_CENTER, label, font, color);
        draw_focus(ui, &response, rect);
        response.on_hover_text("Space");
    }

    /// Lit up while recording is on.
    fn record_button(&mut self, ui: &mut Ui) {
        let on = self.controller.state().recording;
        let (rect, response) = ui.allocate_exact_size(vec2(96.0, HEIGHT), Sense::click());
        if response.clicked() {
            self.controller.apply(Action::ToggleRecording);
        }
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, "Record"));
        let (fill, color) = Lit::accent(on).colors(&response);
        let dot = if on { PANEL } else { ACCENT };
        let painter = ui.painter();
        painter.rect_filled(rect, CORNERS, fill);
        painter.circle_filled(rect.left_center() + vec2(20.0, 0.0), 6.0, dot);
        let text = rect.left_center() + vec2(34.0, 0.0);
        let font = FontId::proportional(14.0);
        painter.text(text, Align2::LEFT_CENTER, "Record", font, color);
        draw_focus(ui, &response, rect);
        response.on_hover_text(
            "Records what you play on the keys A S D F G H J K onto the nearest steps, \
             while a pattern plays.",
        );
    }
}

/// Draws the tempo between two buttons, and returns the new one if it was
/// changed. With such a wide range, a slider would jump over most tempos.
fn turn_tempo(ui: &mut Ui, mut tempo: f64) -> Option<f64> {
    let old = tempo;
    let label = ui.label(RichText::new("Tempo").color(TEXT_DIM));
    if small_button(ui, "−", "1 BPM slower") {
        tempo = slower(tempo);
    }
    let layout = egui::Layout::centered_and_justified(egui::Direction::LeftToRight);
    ui.allocate_ui_with_layout(vec2(92.0, 24.0), layout, |ui| {
        // The number that is about to be added would add or subtract exactly 1.
        let id = ui.next_auto_id();
        if ui.memory(|memory| memory.has_focus(id)) {
            let presses =
                |key| ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key));
            for _ in 0..presses(Key::ArrowUp) {
                tempo = faster(tempo);
            }
            for _ in 0..presses(Key::ArrowDown) {
                tempo = slower(tempo);
            }
        }
        // Two points to a BPM when dragged, and one BPM at a time for
        // VoiceOver.
        let dragged = ui.input(|input| input.pointer.any_down());
        let number = DragValue::new(&mut tempo)
            .range(TEMPO_RANGE)
            .speed(if dragged { 0.5 } else { 1.0 })
            .max_decimals(2)
            .custom_formatter(|tempo, _| ((tempo * 100.0).round() / 100.0).to_string())
            // Or 140 would play at 10 and 14 BPM on the way.
            .update_while_editing(false)
            .suffix(" BPM");
        ui.add(number)
            .labelled_by(label.id)
            .on_hover_text("Drag to change it, with Shift for tenths, or click to type.");
    });
    if small_button(ui, "+", "1 BPM faster") {
        tempo = faster(tempo);
    }
    (tempo != old).then_some(tempo)
}

/// The next whole BPM above.
fn faster(tempo: f64) -> f64 {
    (tempo + 1.0).floor()
}

/// The next whole BPM below.
fn slower(tempo: f64) -> f64 {
    (tempo - 1.0).ceil()
}

fn small_button(ui: &mut Ui, sign: &str, meaning: &str) -> bool {
    let (_, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, meaning));
    draw_button(ui, &response, sign, Lit::Off);
    response.on_hover_text(meaning).clicked()
}

/// A slider with its label and its number in front of it.
fn labelled_slider(
    ui: &mut Ui,
    width: f32,
    number_width: f32,
    slider: egui::Slider,
) -> egui::Response {
    let right = egui::Layout::right_to_left(Align::Center);
    ui.allocate_ui_with_layout(vec2(width, HEIGHT), right, |ui| {
        ui.spacing_mut().interact_size = vec2(number_width, 24.0);
        // What the label and the number leave.
        ui.spacing_mut().slider_width = width - number_width - 54.0;
        ui.add(slider.text_color(TEXT_DIM))
    })
    .inner
}

/// The commands that would otherwise be known only by their shortcuts.
fn file_menu(ui: &mut Ui) -> Option<MenuChoice> {
    let mut choice = None;
    // The space at the right is for a triangle.
    let button = Button::new("File").right_text("   ");
    let button = MenuButton::from_button(button.min_size(vec2(68.0, 28.0)));
    let (response, _) = button.ui(ui, |ui| {
        ui.set_min_width(170.0);
        for (i, group) in FILE_COMMANDS.into_iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            for command in group {
                let modifiers = match command.shift {
                    true => Modifiers::COMMAND.plus(Modifiers::SHIFT),
                    false => Modifiers::COMMAND,
                };
                let shortcut = KeyboardShortcut::new(modifiers, command.key);
                let shortcut = ui.ctx().format_shortcut(&shortcut);
                let item = Button::new(command.name).shortcut_text(shortcut);
                if ui.add(item).clicked() {
                    choice = Some(command.choice);
                }
            }
        }
    });
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "File"));
    let center = response.rect.right_center() - vec2(15.0, 0.0);
    let corners = [vec2(-4.0, -2.0), vec2(4.0, -2.0), vec2(0.0, 3.0)];
    ui.painter().add(egui::Shape::convex_polygon(
        corners.map(|corner| center + corner).to_vec(),
        TEXT,
        Stroke::NONE,
    ));
    choice
}
