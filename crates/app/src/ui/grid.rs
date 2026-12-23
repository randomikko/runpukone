//! The grid: 8 tracks of 16 steps, and what goes with each track.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, DragValue, FontId, Rect, Response, Role,
    Sense, Stroke, StrokeKind, Ui, WidgetInfo, emath::GuiRounding, pos2, vec2,
};
use runpukone_core::{
    Action, PROBABILITY_RANGE, RATCHET_RANGE, STEPS, Step, TRACKS, VELOCITY_RANGE,
};

use super::App;
use super::keys::{SELECT_KEYS, VOICES};
use super::light::brightness;
use super::look::{
    ACCENT, ACCENT_DIM, CONTROL, CORNERS, Choice, GAP, LIGHT, Lit, PANEL, TEXT, TEXT_DIM, choose,
    draw_button, draw_focus, draw_truncated, strong,
};
use crate::platform;

/// A step that is off. Beats 2 and 4 are a little lighter, so the bar can be
/// read at a glance.
const STEP_OFF: Color32 = Color32::from_rgb(0x2b, 0x2e, 0x34);
const STEP_OFF_ALTERNATE: Color32 = Color32::from_rgb(0x3d, 0x41, 0x49);
/// The outline of a step beyond the track length.
const INACTIVE: Color32 = Color32::from_rgb(0x33, 0x36, 0x3d);
/// What the accent colours become on a track that can't be heard.
const SILENT: Color32 = Color32::from_rgb(0x74, 0x77, 0x7f);
const SILENT_DIM: Color32 = Color32::from_rgb(0x48, 0x4b, 0x52);
/// What the accent colours become on a step when its hit is heard. Still orange,
/// so that it can't be mistaken for something chosen.
const ACCENT_LIT: Color32 = Color32::from_rgb(0xff, 0xd2, 0xa8);
const ACCENT_DIM_LIT: Color32 = Color32::from_rgb(0xb8, 0x5f, 0x38);

const HEADER_HEIGHT: f32 = 16.0;
const ROW_GAP: f32 = 6.0;
const KEY_WIDTH: f32 = 22.0;
const NAME_WIDTH: f32 = 98.0;
const SWITCH_WIDTH: f32 = 24.0;
const LENGTH_WIDTH: f32 = 44.0;
/// Between the steps and what is on either side of them.
const MARGIN: f32 = 10.0;

/// A step that the mouse button is being held down on.
pub(super) struct PressedStep {
    pattern: usize,
    track: usize,
    step: usize,
    /// As it was before the press.
    before: Step,
    /// Where the pointer went down.
    y: f32,
    /// Whether the pointer has moved far enough to set a value.
    dragged: bool,
    /// Whether the rest of the press does nothing: see [`App::let_go`].
    over: bool,
}

impl PressedStep {
    /// Makes the rest of the press do nothing.
    pub fn end(&mut self) {
        self.dragged = false;
        self.over = true;
    }
}

impl App {
    /// The header and all tracks, together `height` high.
    pub(super) fn grid(&mut self, ui: &mut Ui, height: f32) {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        header(ui);
        let lights = !platform::is_motion_reduced();
        let rows = height - HEADER_HEIGHT - ROW_GAP * TRACKS as f32;
        let row = (rows / TRACKS as f32).floor().clamp(32.0, 64.0);
        for track in 0..TRACKS {
            self.rows[track] = self.track(ui, track, row, lights);
        }
        if let Some(track) = self.drop_target {
            let stroke = Stroke::new(1.5, LIGHT);
            let around = self.rows[track].expand(2.0);
            ui.painter()
                .rect_stroke(around, CORNERS + 2.0, stroke, StrokeKind::Outside);
        }
    }

    /// One track. `lights` says whether its steps light up when they are heard.
    /// Returns where it is.
    fn track(&mut self, ui: &mut Ui, track: usize, height: f32, lights: bool) -> Rect {
        let (name, key) = VOICES[track];
        let row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let silencing = self.controller.state().project.silencing;
            let audible = silencing.is_audible(track);
            let selected = track == self.selected;

            let (rect, response) = ui.allocate_exact_size(vec2(KEY_WIDTH, height), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, key.name()));
            draw_key(ui, rect, key.name());

            let (_, response) = ui.allocate_exact_size(vec2(NAME_WIDTH, height), Sense::click());
            if response.clicked() {
                self.selected = track;
            }
            let sample = self.controller.state().project.kit.sample(track);
            let sample = sample.map(|sample| sample.name());
            response.widget_info(|| {
                let label = match sample {
                    Some(sample) => format!("{name} track, sample {sample}"),
                    None => format!("{name} track"),
                };
                WidgetInfo::selected(Role::RadioButton, true, selected, label)
            });
            draw_name(ui, &response, track, sample, selected, audible);
            if let Some(sample) = sample {
                response.on_hover_text(format!("Plays the sample “{sample}”"));
            }

            let mute = Action::ToggleMute { track };
            let solo = Action::ToggleSolo { track };
            for (letter, what, on, lit, action) in [
                ("M", "Mute", silencing.muted[track], Lit::Light, mute),
                ("S", "Solo", silencing.soloed[track], Lit::Accent, solo),
            ] {
                let size = vec2(SWITCH_WIDTH, SWITCH_WIDTH);
                let (_, response) = ui.allocate_exact_size(size, Sense::click());
                if response.clicked() {
                    self.controller.apply(action);
                }
                response.widget_info(|| {
                    WidgetInfo::selected(Role::CheckBox, true, on, format!("{what} {name}"))
                });
                draw_button(ui, &response, letter, if on { lit } else { Lit::Off });
                response.on_hover_text(what);
            }

            let area = steps_area(ui, height);
            for step in 0..STEPS {
                let rect = step_rect(area, step);
                let response = ui.interact(
                    rect,
                    ui.scope_id().with(("step", track, step)),
                    Sense::click_and_drag(),
                );
                self.edit_step(ui, &response, track, step);
                let state = self.controller.state();
                let settings = state.shown_pattern().tracks[track].steps[step];
                let on = settings.on;
                let dragged = self
                    .pressed
                    .as_ref()
                    .is_some_and(|p| p.dragged && (p.track, p.step) == (track, step));
                response.widget_info(|| {
                    let label = format!("{name} step {}", step + 1);
                    WidgetInfo::selected(Role::CheckBox, true, on, label)
                });
                let hit = self.controller.heard_hit(track, step).filter(|_| lights);
                let look = StepLook {
                    step: settings,
                    alternate: step / 4 % 2 == 1,
                    active: step < state.shown_pattern().tracks[track].length,
                    audible,
                    playing: state.playheads.is_some_and(|at| at[track] == step),
                    light: hit.map_or(0.0, |hit| brightness(hit, self.output.sample_rate())),
                    shown: dragged.then_some(self.drag_sets),
                };
                draw_step(ui, &response, &look);
                if on {
                    response.on_hover_cursor(CursorIcon::ResizeVertical);
                }
            }
            ui.advance_cursor_after_rect(area.with_max_x(area.max.x + MARGIN - GAP));

            let mut length = self.controller.state().shown_pattern().tracks[track].length;
            let value = DragValue::new(&mut length).range(1..=STEPS).speed(0.1);
            // Its own id in each pattern, so that a drag or a number being typed
            // ends if the pattern changes in the middle of it.
            let length_field = |ui: &mut Ui| ui.add_sized([LENGTH_WIDTH, 24.0], value);
            let response = ui
                .push_id(self.controller.state().pattern, length_field)
                .inner
                .on_hover_text(format!("{name} track length"));
            if response.changed() {
                self.controller
                    .apply(Action::SetTrackLength { track, length });
            }
        });
        row.response.rect
    }

    /// Chooses what dragging a step sets.
    pub(super) fn step_values(&mut self, ui: &mut Ui) {
        ui.colored_label(TEXT_DIM, "Drag steps to set");
        let values = [
            (
                StepValue::Velocity,
                "Velocity",
                "How hard a step hits: how full it is",
            ),
            (
                StepValue::Probability,
                "Probability",
                "How often a step plays: the number on it, if less than 100%",
            ),
            (
                StepValue::Ratchet,
                "Ratchet",
                "How many hits a step holds: the slices it is cut into",
            ),
        ];
        let labels = values.map(|(_, name, _)| format!("Drag sets {name}"));
        let choices = std::array::from_fn::<_, 3, _>(|i| {
            let (what, name, help) = values[i];
            Choice {
                name,
                label: &labels[i],
                help,
                chosen: self.drag_sets == what,
            }
        });
        for (response, (what, ..)) in choose(ui, 84.0, choices).iter().zip(values) {
            if response.clicked() {
                self.drag_sets = what;
            }
        }
    }

    /// A press turns a step on at once, like a hardware pad. Dragging up or
    /// down from there sets a value, so a step that is already on waits for the
    /// release before it turns off.
    fn edit_step(&mut self, ui: &Ui, response: &Response, track: usize, step: usize) {
        /// Points the pointer may wander during a click.
        const SLACK: f32 = 4.0;
        let (pressed, down, pointer) = ui.input(|input| {
            let pointer = &input.pointer;
            let (pressed, down) = (pointer.primary_pressed(), pointer.primary_down());
            (pressed, down, pointer.interact_pos())
        });
        if pressed
            && response.is_pointer_button_down_on()
            && let Some(pointer) = pointer
        {
            self.selected = track;
            let before = self.controller.state().shown_pattern().tracks[track].steps[step];
            if !before.on {
                self.controller.apply(Action::ToggleStep { track, step });
            }
            self.pressed = Some(PressedStep {
                pattern: self.controller.state().pattern,
                track,
                step,
                before,
                y: pointer.y,
                dragged: false,
                over: false,
            });
        }
        let Some(press) = &mut self.pressed else {
            // Pressed and released between two frames, or by other means than
            // a pointer.
            if response.clicked() {
                self.controller.apply(Action::ToggleStep { track, step });
            }
            return;
        };
        if (press.track, press.step) != (track, step) {
            return;
        }
        if press.pattern != self.controller.state().pattern {
            // The grid has gone over to another pattern under the pointer.
            press.end();
        }
        if press.over {
            if !down {
                self.pressed = None;
            }
        } else if down {
            let up = pointer.map_or(0.0, |pointer| press.y - pointer.y);
            press.dragged |= up.abs() > SLACK;
            if press.dragged {
                let what = self.drag_sets;
                let (min, max) = what.range();
                let value = f32::from(what.of(&press.before)) + up / what.travel();
                let value = value.round().clamp(min.into(), max.into()) as u8;
                let now = self.controller.state().shown_pattern().tracks[track].steps[step];
                if value != what.of(&now) {
                    self.controller.apply(what.set(track, step, value));
                }
            }
        } else {
            let released_on_step = pointer.is_some_and(|at| response.rect.contains(at));
            if press.before.on && !press.dragged && released_on_step {
                self.controller.apply(Action::ToggleStep { track, step });
            }
            self.pressed = None;
        }
    }
}

/// The place of the steps in a row that has been drawn up to them.
fn steps_area(ui: &Ui, height: f32) -> Rect {
    let row = ui.available_rect_before_wrap();
    Rect::from_min_max(
        pos2(row.left() + MARGIN - GAP, row.center().y - height / 2.0),
        pos2(
            row.right() - LENGTH_WIDTH - MARGIN,
            row.center().y + height / 2.0,
        ),
    )
}

/// The place of a step in the area of all steps. There is more space between
/// beats than within them.
fn step_rect(area: Rect, step: usize) -> Rect {
    const SPACE: f32 = 4.0;
    const BEAT_SPACE: f32 = 6.0;
    let spaces = SPACE * (STEPS - 1) as f32 + BEAT_SPACE * (STEPS / 4 - 1) as f32;
    let width = (area.width() - spaces) / STEPS as f32;
    let left = area.left() + (width + SPACE) * step as f32 + BEAT_SPACE * (step / 4) as f32;
    Rect::from_x_y_ranges(left..=left + width, area.y_range())
}

/// Numbers the steps and names the columns.
fn header(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let size = vec2(
            KEY_WIDTH + NAME_WIDTH + 2.0 * SWITCH_WIDTH + 3.0 * GAP,
            HEADER_HEIGHT,
        );
        let (left, _) = ui.allocate_exact_size(size, Sense::hover());
        let font = FontId::proportional(11.0);
        let painter = ui.painter();
        let key = left.left_center() + vec2(KEY_WIDTH / 2.0, 0.0);
        painter.text(key, Align2::CENTER_CENTER, "Key", font.clone(), TEXT_DIM);
        let track = left.left_center() + vec2(KEY_WIDTH + GAP + 8.0, 0.0);
        painter.text(track, Align2::LEFT_CENTER, "Track", font.clone(), TEXT_DIM);
        let area = steps_area(ui, HEADER_HEIGHT);
        for step in 0..STEPS {
            let (font, color) = match step % 4 {
                0 => (strong(11.0), TEXT),
                _ => (font.clone(), TEXT_DIM),
            };
            let center = step_rect(area, step).center();
            ui.painter()
                .text(center, Align2::CENTER_CENTER, step + 1, font, color);
        }
        ui.advance_cursor_after_rect(area.with_max_x(area.max.x + MARGIN - GAP));
        let label = egui::Label::new(egui::RichText::new("Length").size(11.0).color(TEXT_DIM));
        ui.add_sized([LENGTH_WIDTH, HEADER_HEIGHT], label);
    });
}

/// A number that a step holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StepValue {
    Velocity,
    Probability,
    Ratchet,
}

impl StepValue {
    fn range(self) -> (u8, u8) {
        match self {
            Self::Velocity => VELOCITY_RANGE,
            Self::Probability => PROBABILITY_RANGE,
            Self::Ratchet => RATCHET_RANGE,
        }
        .into_inner()
    }

    /// Points to drag for each unit.
    fn travel(self) -> f32 {
        match self {
            Self::Velocity | Self::Probability => 1.0,
            Self::Ratchet => 16.0,
        }
    }

    fn of(self, step: &Step) -> u8 {
        match self {
            Self::Velocity => step.velocity,
            Self::Probability => step.probability,
            Self::Ratchet => step.ratchet,
        }
    }

    fn set(self, track: usize, step: usize, value: u8) -> Action {
        match self {
            Self::Velocity => Action::SetVelocity {
                track,
                step,
                velocity: value,
            },
            Self::Probability => Action::SetProbability {
                track,
                step,
                probability: value,
            },
            Self::Ratchet => Action::SetRatchet {
                track,
                step,
                ratchet: value,
            },
        }
    }

    fn text(self, value: u8) -> String {
        match self {
            Self::Velocity => value.to_string(),
            Self::Probability => format!("{value}%"),
            Self::Ratchet => format!("×{value}"),
        }
    }
}

struct StepLook {
    step: Step,
    alternate: bool,
    /// Whether the step is within the track length.
    active: bool,
    /// Whether the track can be heard.
    audible: bool,
    playing: bool,
    /// How brightly it is lit by its latest hit, from 0 to 1.
    light: f32,
    /// The value being dragged, shown as a number.
    shown: Option<StepValue>,
}

/// A step that is on is filled up to its velocity, cut into as many slices as
/// the ratchet has hits, and has its probability written below if that isn't
/// 100%. It is brighter while it is lit. A step beyond the track length is only
/// an outline.
fn draw_step(ui: &Ui, response: &Response, look: &StepLook) {
    const NUMBER_HEIGHT: f32 = 14.0;
    let painter = ui.painter();
    let rect = response.rect.round_to_pixels(painter.pixels_per_point());
    let (full, dim) = match (look.active, look.audible) {
        (true, true) => (ACCENT, ACCENT_DIM),
        (true, false) => (SILENT, SILENT_DIM),
        // Dimmer still, and without a background.
        (false, true) => (ACCENT_DIM, PANEL),
        (false, false) => (SILENT_DIM, PANEL),
    };
    // Both parts get brighter by as much, so that the velocity can be read.
    let full = full.lerp_to_gamma(ACCENT_LIT, look.light);
    let dim = dim.lerp_to_gamma(ACCENT_DIM_LIT, look.light);
    let probability = look.step.probability;
    // A value being dragged takes its place.
    let numbered = look.step.on && look.shown.is_none() && probability < *PROBABILITY_RANGE.end();
    if look.step.on {
        let mut corners = CornerRadius::same(CORNERS as u8);
        let mut body = rect;
        if numbered {
            body.max.y -= NUMBER_HEIGHT;
            corners.sw = 0;
            corners.se = 0;
        }
        painter.rect_filled(body, corners, dim);
        // The higher the velocity, the fuller the step.
        let fullness = f32::from(look.step.velocity) / f32::from(*VELOCITY_RANGE.end());
        let top = body.bottom() - body.height() * fullness;
        painter
            .with_clip_rect(body.with_min_y(top).intersect(painter.clip_rect()))
            .rect_filled(body, corners, full);
        let hits = look.step.ratchet;
        for cut in 1..hits {
            let x = body.left() + body.width() * f32::from(cut) / f32::from(hits);
            painter.vline(x, body.y_range(), Stroke::new(2.5, PANEL));
        }
        if numbered {
            let mut corners = CornerRadius::same(CORNERS as u8);
            corners.nw = 0;
            corners.ne = 0;
            let number = rect.with_min_y(body.max.y);
            painter.rect_filled(number, corners, if look.active { CONTROL } else { PANEL });
            painter.text(
                number.center(),
                Align2::CENTER_CENTER,
                StepValue::Probability.text(probability),
                strong(11.0),
                if look.active { LIGHT } else { TEXT_DIM },
            );
        }
    } else if look.active {
        let color = match look.alternate {
            false => STEP_OFF,
            true => STEP_OFF_ALTERNATE,
        };
        painter.rect_filled(rect, CORNERS, color);
    }
    if !look.active {
        let color = if look.step.on { full } else { INACTIVE };
        painter.rect_stroke(rect, CORNERS, Stroke::new(1.0, color), StrokeKind::Inside);
    }
    if let Some(value) = look.shown {
        let text = value.text(value.of(&look.step));
        let galley = painter.layout_no_wrap(text, strong(15.0), LIGHT);
        let place = Align2::CENTER_CENTER.align_size_within_rect(galley.size(), rect);
        painter.rect_filled(place.expand2(vec2(4.0, 1.0)), 3.0, PANEL);
        painter.galley(place.min, galley, LIGHT);
    }
    if look.playing {
        // Around the step, so that it hides nothing of it.
        let stroke = Stroke::new(2.0, LIGHT);
        painter.rect_stroke(rect, CORNERS, stroke, StrokeKind::Outside);
    } else if response.hovered() {
        let stroke = Stroke::new(1.0, TEXT_DIM);
        painter.rect_stroke(rect, CORNERS, stroke, StrokeKind::Outside);
    }
    // Well inside, or it would look like a playhead.
    draw_focus(ui, response, rect.shrink(7.0));
}

/// The key that plays the voice, drawn as a key.
fn draw_key(ui: &Ui, rect: Rect, key: &str) {
    let cap = Rect::from_center_size(rect.center(), vec2(KEY_WIDTH, KEY_WIDTH));
    let stroke = Stroke::new(1.0, SILENT_DIM);
    ui.painter()
        .rect_stroke(cap, CORNERS, stroke, StrokeKind::Inside);
    let font = FontId::proportional(12.0);
    ui.painter()
        .text(cap.center(), Align2::CENTER_CENTER, key, font, TEXT);
}

/// The track's number, which is also the key that selects it, its name, and below
/// that the name of its sample, if it has one.
fn draw_name(
    ui: &Ui,
    response: &Response,
    track: usize,
    sample: Option<&str>,
    selected: bool,
    audible: bool,
) {
    let rect = response.rect;
    let painter = ui.painter();
    let (fill, color) = Lit::light(selected).colors(response);
    if selected || response.hovered() {
        painter.rect_filled(rect, CORNERS, fill);
    }
    let left = rect.left_center() + vec2(8.0, 0.0);
    let number = SELECT_KEYS[track].name();
    let dim = if selected { color } else { TEXT_DIM };
    painter.text(
        left,
        Align2::LEFT_CENTER,
        number,
        FontId::proportional(11.0),
        dim,
    );
    let color = if audible { color } else { dim };
    let font = if selected {
        strong(13.0)
    } else {
        FontId::proportional(13.0)
    };
    let mut left = left + vec2(14.0, 0.0);
    if let Some(sample) = sample {
        let below = left + vec2(0.0, 8.0);
        let width = rect.right() - below.x - 4.0;
        draw_truncated(ui, below, width, sample, 10.5, dim);
        left.y -= 7.0;
    }
    painter.text(left, Align2::LEFT_CENTER, VOICES[track].0, font, color);
    draw_focus(ui, response, rect);
}
