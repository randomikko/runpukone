//! The selected track: its sound and its knobs. Also how any knob is drawn and
//! turned.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align2, Button, Color32, CursorIcon, FontId, OpenUrl, Pos2, Rect, RectAlign, RichText,
    Role, Sense, Stroke, Tooltip, Ui, Vec2, WidgetInfo, containers::menu::MenuButton, vec2,
};
use runpukone_core::{Action, Knob};

use super::App;
use super::keys::VOICES;
use super::look::{
    ACCENT, CONTROL, CORNERS, GAP, LIGHT, SCALE, SURFACE, TEXT, TEXT_DIM, draw_focus,
    draw_menu_mark, draw_truncated, strong,
};
use crate::kits::KITS;
use crate::samples::LIBRARIES;

/// The height of [`App::track_knobs`].
pub(super) const TRACK_PANEL_HEIGHT: f32 = KNOB_SIZE.y + 2.0 * PADDING.y;
pub(super) const PADDING: Vec2 = vec2(14.0, 8.0);
const KNOB_SIZE: Vec2 = vec2(82.0, 86.0);

impl App {
    /// The selected track: its voice, and how much of it goes to each effect.
    pub(super) fn track_knobs(&mut self, ui: &mut Ui) {
        let track = self.selected;
        let (name, key) = VOICES[track];
        panel(ui, TRACK_PANEL_HEIGHT, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(104.0, KNOB_SIZE.y), Sense::hover());
            let title = rect.left_top() + vec2(0.0, 14.0);
            let painter = ui.painter();
            painter.text(title, Align2::LEFT_CENTER, name, strong(17.0), LIGHT);
            let place = format!("Track {}, key {}", track + 1, key.name());
            let sample = self.controller.state().project.kit.sample(track);
            let text = sample.map_or(&*place, |sample| sample.name());
            let below = title + vec2(0.0, 21.0);
            draw_truncated(ui, below, rect.width(), text, 12.0, TEXT_DIM);
            let button = rect.with_min_y(rect.max.y - 26.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(button), |ui| {
                self.sample_menu(ui, track);
            });
            // Its own id for each track, so that a drag ends if another track is
            // selected in the middle of it.
            ui.push_id(track, |ui| {
                let kit = &self.controller.state().project.kit;
                for &knob in kit.knobs(track) {
                    let kit = &self.controller.state().project.kit;
                    let (value, default) = (kit.get(track, knob), kit.default_of(track, knob));
                    if let Some(value) = turn_knob(ui, name, knob, default, value) {
                        self.controller
                            .apply(Action::SetKnob { track, knob, value });
                    }
                }
                let sends = 2.0 * (KNOB_SIZE.x + GAP) + SEPARATOR_WIDTH;
                ui.add_space((ui.available_width() - sends).max(0.0));
                separator(ui, KNOB_SIZE.y);
                self.sends(ui);
            });
        });
    }

    /// Loads a sample onto a track or takes it away, and shows where to get some.
    fn sample_menu(&mut self, ui: &mut Ui, track: usize) {
        let has_sample = self.controller.state().project.kit.sample(track).is_some();
        // The space at the right is for a triangle.
        let button = Button::new("Sample").right_text("   ");
        let button = MenuButton::from_button(button.min_size(vec2(88.0, 24.0)));
        let (response, _) = button.ui(ui, |ui| {
            ui.set_min_width(210.0);
            if ui.button("Load a WAV file…").clicked() {
                self.loader.ask_for(track);
            }
            let back = Button::new("Back to the synthesized voice");
            if ui.add_enabled(has_sample, back).clicked() {
                self.controller.apply(Action::RemoveSample { track });
            }
            ui.separator();
            ui.add_enabled_ui(!self.kits.is_loading(), |ui| {
                ui.menu_button("Get a kit for all tracks", |ui| self.kit_choices(ui));
            });
            ui.separator();
            ui.label(RichText::new("Find free samples on the web").color(TEXT_DIM));
            for library in LIBRARIES {
                let item = ui.button(library.name).on_hover_text(library.about);
                if item.clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(library.url));
                }
            }
        });
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Sample"));
        draw_menu_mark(ui, &response);
        response.on_hover_text("Play a WAV file on this track. You can also drop one on it.");
    }

    /// The ready-made kits, which are downloaded when chosen.
    fn kit_choices(&mut self, ui: &mut Ui) {
        ui.set_min_width(170.0);
        for kit in &KITS {
            let size = RichText::new(kit.size).color(TEXT_DIM);
            let item = ui.add(Button::new(kit.name).right_text(size));
            // Beside the list, so that it doesn't cover the other kits.
            let mut details = Tooltip::for_enabled(&item);
            details.popup = details.popup.align(RectAlign::RIGHT_START);
            details.show(|ui| ui.label(kit.details()));
            if item.clicked() {
                self.kits.start(kit, &self.controller, ui.ctx());
            }
        }
    }
}

/// A flat surface with knobs on it, side by side.
pub(super) fn panel(ui: &mut Ui, height: f32, contents: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CORNERS + 2.0, SURFACE);
    let builder = egui::UiBuilder::new()
        .max_rect(rect.shrink2(PADDING))
        .layout(egui::Layout::left_to_right(egui::Align::Center));
    let mut inside = ui.new_child(builder);
    inside.spacing_mut().item_spacing.x = GAP;
    contents(&mut inside);
}

/// How much room [`separator`] takes, without the gaps around it.
pub(super) const SEPARATOR_WIDTH: f32 = 17.0;

/// A line between groups of knobs.
pub(super) fn separator(ui: &mut Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(SEPARATOR_WIDTH, height), Sense::hover());
    let stroke = Stroke::new(1.0, CONTROL);
    ui.painter().vline(rect.center().x, rect.y_range(), stroke);
}

/// What a knob shows and how far it turns.
pub(super) struct Dial<'a> {
    pub name: &'a str,
    /// Its full name, for screen readers.
    pub label: &'a str,
    pub range: RangeInclusive<f64>,
    pub default: f64,
    pub show: &'a dyn Fn(f64) -> String,
    pub size: DialSize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DialSize {
    /// The name is above the knob and the value below it.
    Large,
    /// Both are beside it.
    Small,
}

/// A knob of a voice: see [`turn_dial`].
fn turn_knob(ui: &mut Ui, voice: &str, knob: Knob, default: f64, value: f64) -> Option<f64> {
    let name = knob.name();
    let dial = Dial {
        name,
        label: &format!("{voice} {name}"),
        range: knob.range(),
        default,
        show: &|value| knob_value(knob, value),
        size: DialSize::Large,
    };
    turn_dial(ui, &dial, value)
}

/// The size of a [`DialSize::Small`] knob with its texts.
pub(super) const SMALL_KNOB_SIZE: Vec2 = vec2(98.0, 38.0);

/// Draws a knob and returns its new value if it was turned: by dragging up or
/// down, or by double-clicking to go back to the default.
pub(super) fn turn_dial(ui: &mut Ui, dial: &Dial, value: f64) -> Option<f64> {
    /// How far to drag from one end of the range to the other.
    const TRAVEL: f64 = 160.0;
    let (min, max) = dial.range.clone().into_inner();
    let size = match dial.size {
        DialSize::Large => KNOB_SIZE,
        DialSize::Small => SMALL_KNOB_SIZE,
    };
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let response = response.on_hover_cursor(CursorIcon::ResizeVertical);
    let turned = if response.double_clicked() {
        Some(dial.default)
    } else {
        let dragged = -f64::from(response.drag_delta().y) / TRAVEL * (max - min);
        (dragged != 0.0).then(|| (value + dragged).clamp(min, max))
    };
    let value = turned.unwrap_or(value);
    response.widget_info(|| WidgetInfo::slider(true, value, dial.label));

    let name_color = match response.hovered() || response.dragged() {
        true => LIGHT,
        false => TEXT_DIM,
    };
    let text = (dial.show)(value);
    let painter = ui.painter();
    match dial.size {
        DialSize::Large => {
            let font = FontId::proportional(12.5);
            painter.text(
                rect.center_top(),
                Align2::CENTER_TOP,
                dial.name,
                font.clone(),
                name_color,
            );
            painter.text(
                rect.center_bottom(),
                Align2::CENTER_BOTTOM,
                text,
                font,
                TEXT,
            );
            draw_dial(ui, rect.center(), 23.0, 4.0, dial, value);
        }
        DialSize::Small => {
            let center = rect.left_center() + vec2(19.0, 1.0);
            draw_dial(ui, center, 16.0, 3.0, dial, value);
            draw_beside(ui, rect, dial.name, &text, name_color);
        }
    }
    draw_focus(ui, &response, rect);
    turned
}

/// Writes the name and the value of a small knob beside it.
fn draw_beside(ui: &Ui, rect: Rect, name: &str, value: &str, name_color: Color32) {
    let left = rect.left_center() + vec2(42.0, 0.0);
    let font = FontId::proportional(12.0);
    let painter = ui.painter();
    painter.text(
        left - vec2(0.0, 8.0),
        Align2::LEFT_CENTER,
        name,
        font.clone(),
        name_color,
    );
    painter.text(
        left + vec2(0.0, 8.0),
        Align2::LEFT_CENTER,
        value,
        font,
        TEXT,
    );
}

/// The knob itself, with a scale around it that is filled up to the value.
fn draw_dial(ui: &Ui, center: Pos2, radius: f32, thickness: f32, dial: &Dial, value: f64) {
    let (min, max) = dial.range.clone().into_inner();
    let painter = ui.painter();
    // Turns 270 degrees, with the gap at the bottom.
    let direction = |value: f64| {
        let turn = ((value - min) / (max - min)) as f32;
        Vec2::angled((0.75 + 1.5 * turn) * std::f32::consts::PI)
    };
    let arc = |from: f64, to: f64, color| {
        let points = (0..=48)
            .map(|i| center + radius * direction(from + (to - from) * f64::from(i) / 48.0))
            .collect();
        painter.line(points, Stroke::new(thickness, color));
    };
    arc(min, max, SCALE);
    // Knobs that go both ways from zero fill from there.
    if value != 0.0 {
        arc(0.0, value, ACCENT);
    }
    painter.circle_filled(center, radius - thickness - 2.0, CONTROL);
    let tip = radius - thickness - 3.0;
    painter.line_segment(
        [
            center + 0.35 * tip * direction(value),
            center + tip * direction(value),
        ],
        Stroke::new(2.0, LIGHT),
    );
}

fn knob_value(knob: Knob, value: f64) -> String {
    let whole = value.round();
    match knob {
        Knob::Pan if whole < 0.0 => format!("L {}", -whole),
        Knob::Pan if whole > 0.0 => format!("R {whole}"),
        Knob::Pan => "Centre".into(),
        // Adding zero turns "-0.0" into "+0.0".
        Knob::Tune => format!("{:+.1} st", (value * 10.0).round() / 10.0 + 0.0),
        _ => whole.to_string(),
    }
}
