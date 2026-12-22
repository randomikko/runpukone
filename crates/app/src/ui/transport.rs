//! The top row: playing, recording, tempo and swing, and what concerns the
//! project as a whole.

use eframe::egui::{
    self, Align, Align2, Button, FontId, Key, KeyboardShortcut, Modifiers, Role, Sense, Stroke, Ui,
    WidgetInfo, containers::menu::MenuButton, vec2,
};
use runpukone_core::{Action, SWING_RANGE, TEMPO_RANGE};

use super::App;
use super::look::{ACCENT, CORNERS, GAP, Lit, PANEL, TEXT, TEXT_DIM, draw_focus, triangle};
use crate::files::Request;

const HEIGHT: f32 = 36.0;

/// What has been chosen in the Project menu.
pub(super) enum MenuChoice {
    Request(Request),
    /// Undo or redo.
    Edit(Action),
}

impl App {
    pub(super) fn transport(&mut self, ui: &mut Ui) -> Option<MenuChoice> {
        let left = egui::Layout::left_to_right(Align::Center);
        let size = vec2(ui.available_width(), HEIGHT);
        ui.allocate_ui_with_layout(size, left, |ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            self.play_button(ui);
            self.record_button(ui);
            ui.add_space(16.0);
            let mut tempo = self.controller.state().project.tempo;
            let slider = egui::Slider::new(&mut tempo, TEMPO_RANGE)
                .text("Tempo")
                .suffix(" BPM")
                .fixed_decimals(1);
            if labelled_slider(ui, 236.0, 78.0, slider).changed() {
                self.controller.apply(Action::SetTempo(tempo));
            }
            ui.add_space(12.0);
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
                project_menu(ui)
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
fn project_menu(ui: &mut Ui) -> Option<MenuChoice> {
    const SHIFT_COMMAND: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    let mut choice = None;
    // The space at the right is for a triangle.
    let button = Button::new("Project").right_text("   ");
    let button = MenuButton::from_button(button.min_size(vec2(88.0, 28.0)));
    let (response, _) = button.ui(ui, |ui| {
        ui.set_min_width(170.0);
        let mut item = |ui: &mut Ui, name: &str, modifiers, key, meaning| {
            let shortcut = ui
                .ctx()
                .format_shortcut(&KeyboardShortcut::new(modifiers, key));
            if ui.add(Button::new(name).shortcut_text(shortcut)).clicked() {
                choice = Some(meaning);
            }
        };
        for (name, modifiers, key, request) in [
            ("New", Modifiers::COMMAND, Key::N, Request::New),
            ("Open…", Modifiers::COMMAND, Key::O, Request::Open),
            ("Save", Modifiers::COMMAND, Key::S, Request::Save),
            ("Save as…", SHIFT_COMMAND, Key::S, Request::SaveAs),
        ] {
            item(ui, name, modifiers, key, MenuChoice::Request(request));
        }
        ui.separator();
        for (name, modifiers, action) in [
            ("Undo", Modifiers::COMMAND, Action::Undo),
            ("Redo", SHIFT_COMMAND, Action::Redo),
        ] {
            item(ui, name, modifiers, Key::Z, MenuChoice::Edit(action));
        }
    });
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Project"));
    let center = response.rect.right_center() - vec2(15.0, 0.0);
    let corners = [vec2(-4.0, -2.0), vec2(4.0, -2.0), vec2(0.0, 3.0)];
    ui.painter().add(egui::Shape::convex_polygon(
        corners.map(|corner| center + corner).to_vec(),
        TEXT,
        Stroke::NONE,
    ));
    choice
}
