//! The knobs: those of the selected track, and how any knob is drawn and turned.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2, WidgetInfo,
    vec2,
};
use runpukone_core::{Action, Knob};

use super::App;
use super::keys::VOICES;
use super::look::{
    ACCENT, CONTROL, CORNERS, GAP, LIGHT, SCALE, SURFACE, TEXT, TEXT_DIM, draw_focus, strong,
};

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
            let painter = ui.painter();
            let title = rect.left_center() - vec2(0.0, 9.0);
            painter.text(title, Align2::LEFT_CENTER, name, strong(17.0), LIGHT);
            painter.text(
                rect.left_center() + vec2(0.0, 12.0),
                Align2::LEFT_CENTER,
                format!("Track {}, key {}", track + 1, key.name()),
                FontId::proportional(12.0),
                TEXT_DIM,
            );
            // Its own id for each track, so that a drag ends if another track is
            // selected in the middle of it.
            ui.push_id(track, |ui| {
                for &knob in Knob::of(track) {
                    let value = self.controller.state().project.kit.get(track, knob);
                    if let Some(value) = turn_knob(ui, name, knob, value) {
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
fn turn_knob(ui: &mut Ui, voice: &str, knob: Knob, value: f64) -> Option<f64> {
    let name = knob_name(knob);
    let dial = Dial {
        name,
        label: &format!("{voice} {name}"),
        range: knob.range(),
        default: knob.default(),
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

fn knob_name(knob: Knob) -> &'static str {
    match knob {
        Knob::Level => "Level",
        Knob::Pan => "Pan",
        Knob::Tune => "Tune",
        Knob::Decay => "Decay",
        Knob::Click => "Click",
        Knob::Drive => "Drive",
        Knob::Snappiness => "Snappiness",
        Knob::Tone => "Tone",
        Knob::Spread => "Spread",
        Knob::Sweep => "Sweep",
    }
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
