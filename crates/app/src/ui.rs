//! Draws the core's state and turns clicks and keys into actions.

use eframe::egui::{
    self, Align2, Color32, FontId, Key, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, vec2,
};
use runpukone_core::{Action, Controller, Knob, STEPS, TEMPO_RANGE, TRACKS};

use crate::audio::AudioOutput;

pub const WINDOW_SIZE: Vec2 = vec2(960.0, 606.0);

const PANEL: Color32 = Color32::from_rgb(0x17, 0x18, 0x1b);
const STEP_OFF: Color32 = Color32::from_rgb(0x2b, 0x2d, 0x32);
/// Beats 2 and 4 are a little lighter, so the bar can be read at a glance.
const STEP_OFF_ALTERNATE: Color32 = Color32::from_rgb(0x38, 0x3b, 0x41);
const PLAYHEAD: Color32 = Color32::from_rgb(0xf2, 0xf0, 0xea);
const TEXT: Color32 = Color32::from_rgb(0xc9, 0xc8, 0xc3);
const TEXT_DIM: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x88);
const ACCENT: Color32 = Color32::from_rgb(0xff, 0x6a, 0x2b);

/// Each track's name and the key that plays its voice.
const VOICES: [(&str, Key); TRACKS] = [
    ("Kick", Key::A),
    ("Snare", Key::S),
    ("Clap", Key::D),
    ("Closed hat", Key::F),
    ("Open hat", Key::G),
    ("Tom", Key::H),
    ("Rimshot", Key::J),
    ("Cowbell", Key::K),
];

/// The keys that select each track.
const SELECT_KEYS: [Key; TRACKS] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
];

pub struct App {
    controller: Controller,
    output: AudioOutput,
    /// The track whose knobs are shown.
    selected: usize,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|style| {
            style.visuals.panel_fill = PANEL;
            style.visuals.override_text_color = Some(TEXT);
            style.visuals.selection.bg_fill = ACCENT;
        });
        let repaint = ctx.clone();
        let (output, controller) = AudioOutput::start(move || repaint.request_repaint());
        Self {
            controller,
            output,
            selected: 0,
        }
    }

    fn follow_playback(&mut self) {
        self.controller.update(self.output.heard_frame());
        self.controller.take_hits();
    }

    fn toggle_play(&mut self) {
        self.controller.apply(if self.controller.state().playing {
            Action::Stop
        } else {
            Action::Play
        });
    }

    fn transport(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let label = if self.controller.state().playing {
                "Stop"
            } else {
                "Play"
            };
            if ui
                .add_sized([72.0, 28.0], egui::Button::new(label))
                .clicked()
            {
                self.toggle_play();
            }
            ui.add_space(16.0);
            let mut tempo = self.controller.state().tempo;
            let slider = egui::Slider::new(&mut tempo, TEMPO_RANGE)
                .text("Tempo")
                .suffix(" BPM")
                .fixed_decimals(1);
            if ui.add(slider).changed() {
                self.controller.apply(Action::SetTempo(tempo));
            }
            let dropouts = self.output.dropouts();
            if dropouts > 0 {
                ui.label(format!("Dropouts: {dropouts}"));
            }
            if let Some(problem) = self.output.problem() {
                ui.colored_label(ACCENT, problem);
            }
        });
    }

    fn track(&mut self, ui: &mut Ui, track: usize) {
        const KEY_WIDTH: f32 = 16.0;
        const NAME_WIDTH: f32 = 86.0;
        const SWITCH_WIDTH: f32 = 24.0;
        const GAP: f32 = 6.0;
        const STEP_HEIGHT: f32 = 40.0;
        let (name, key) = VOICES[track];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(vec2(KEY_WIDTH, STEP_HEIGHT), left, |ui| {
                ui.set_min_width(KEY_WIDTH);
                ui.colored_label(TEXT_DIM, key.name());
            });
            let silencing = self.controller.state().silencing;
            let selected = track == self.selected;
            let (rect, response) =
                ui.allocate_exact_size(vec2(NAME_WIDTH, STEP_HEIGHT), Sense::click());
            if just_pressed(ui, &response) {
                self.selected = track;
            }
            response.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, selected, format!("{name} track"))
            });
            draw_name(ui, rect, name, selected, silencing.is_audible(track));
            let mute = Action::ToggleMute { track };
            let solo = Action::ToggleSolo { track };
            for (letter, what, on, action) in [
                ("M", "Mute", silencing.muted[track], mute),
                ("S", "Solo", silencing.soloed[track], solo),
            ] {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(SWITCH_WIDTH, SWITCH_WIDTH), Sense::click());
                if just_pressed(ui, &response) {
                    self.controller.apply(action);
                }
                response.widget_info(|| {
                    WidgetInfo::selected(Role::CheckBox, true, on, format!("{what} {name}"))
                });
                draw_switch(ui, rect, letter, on);
            }
            let width = (ui.available_width() - GAP * (STEPS - 1) as f32) / STEPS as f32;
            for step in 0..STEPS {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(width, STEP_HEIGHT), Sense::click());
                if just_pressed(ui, &response) {
                    self.selected = track;
                    self.controller.apply(Action::ToggleStep { track, step });
                }
                let state = self.controller.state();
                response.widget_info(|| {
                    let label = format!("{name} step {}", step + 1);
                    WidgetInfo::selected(Role::CheckBox, true, state.steps[track][step], label)
                });
                draw_step(
                    ui,
                    rect,
                    step,
                    state.steps[track][step],
                    state.playhead == Some(step),
                );
            }
        });
    }

    /// The knobs of the selected track.
    fn knobs(&mut self, ui: &mut Ui) {
        let track = self.selected;
        let name = VOICES[track].0;
        // Its own id for each track, so that a drag ends if another track is
        // selected in the middle of it.
        ui.push_id(track, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, _) = ui.allocate_exact_size(vec2(108.0, KNOB_SIZE.y), Sense::hover());
                ui.painter().text(
                    rect.left_center(),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(18.0),
                    PLAYHEAD,
                );
                for &knob in Knob::of(track) {
                    let value = self.controller.state().kit.get(track, knob);
                    if let Some(value) = turn_knob(ui, name, knob, value) {
                        self.controller
                            .apply(Action::SetKnob { track, knob, value });
                    }
                }
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.follow_playback();
        if space_pressed(ui) {
            self.toggle_play();
        }
        for key in keys_pressed(ui) {
            if let Some(track) = VOICES.iter().position(|(_, voice_key)| *voice_key == key) {
                self.controller.apply(Action::PlayVoice { track });
            }
            // Digits may also be on their way to a number being typed.
            if let Some(track) = SELECT_KEYS.iter().position(|select_key| *select_key == key)
                && !ui.ctx().text_edit_focused()
            {
                self.selected = track;
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL).inner_margin(20.0))
            .show(ui, |ui| {
                self.transport(ui);
                ui.add_space(20.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                for track in 0..TRACKS {
                    self.track(ui, track);
                }
                ui.add_space(16.0);
                self.knobs(ui);
            });
        if self.controller.state().playing {
            ui.ctx().request_repaint();
        }
    }
}

fn draw_step(ui: &Ui, rect: Rect, step: usize, on: bool, playing: bool) {
    let fill = match (on, step / 4 % 2) {
        (true, _) => ACCENT,
        (false, 0) => STEP_OFF,
        (false, _) => STEP_OFF_ALTERNATE,
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    if playing {
        let stroke = egui::Stroke::new(2.0, PLAYHEAD);
        ui.painter()
            .rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
    }
}

/// Whether the mouse button has just gone down on something. Pads and switches
/// act on this rather than on release, like hardware.
fn just_pressed(ui: &Ui, response: &Response) -> bool {
    response.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed())
}

fn draw_name(ui: &Ui, rect: Rect, name: &str, selected: bool, audible: bool) {
    if selected {
        ui.painter().rect_filled(rect, 4.0, STEP_OFF_ALTERNATE);
    }
    let color = match (audible, selected) {
        (false, _) => TEXT_DIM,
        (true, false) => TEXT,
        (true, true) => PLAYHEAD,
    };
    ui.painter().text(
        rect.left_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.0),
        color,
    );
}

fn draw_switch(ui: &Ui, rect: Rect, letter: &str, on: bool) {
    let (fill, text) = if on {
        (ACCENT, PANEL)
    } else {
        (STEP_OFF, TEXT_DIM)
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        FontId::proportional(12.0),
        text,
    );
}

const KNOB_SIZE: Vec2 = vec2(92.0, 100.0);

/// Draws a knob and returns its new value if it was turned: by dragging up or
/// down, or by double-clicking to go back to the default.
fn turn_knob(ui: &mut Ui, voice: &str, knob: Knob, value: f64) -> Option<f64> {
    /// How far to drag from one end of the range to the other.
    const TRAVEL: f64 = 160.0;
    const RADIUS: f32 = 24.0;
    let (min, max) = knob.range().into_inner();
    let (rect, response) = ui.allocate_exact_size(KNOB_SIZE, Sense::click_and_drag());
    let response = response.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    let turned = if response.double_clicked() {
        Some(knob.default())
    } else {
        let dragged = -f64::from(response.drag_delta().y) / TRAVEL * (max - min);
        (dragged != 0.0).then(|| (value + dragged).clamp(min, max))
    };
    let value = turned.unwrap_or(value);
    let name = knob_name(knob);
    response.widget_info(|| WidgetInfo::slider(true, value, format!("{voice} {name}")));

    let painter = ui.painter();
    let center = rect.center();
    let font = FontId::proportional(13.0);
    painter.text(
        rect.center_top(),
        Align2::CENTER_TOP,
        name,
        font.clone(),
        TEXT_DIM,
    );
    painter.text(
        rect.center_bottom(),
        Align2::CENTER_BOTTOM,
        knob_value(knob, value),
        font,
        TEXT,
    );
    // Turns 270 degrees, with the gap at the bottom.
    let direction = |value: f64| {
        let turn = ((value - min) / (max - min)) as f32;
        Vec2::angled((0.75 + 1.5 * turn) * std::f32::consts::PI)
    };
    let arc = |from: f64, to: f64, color| {
        let points = (0..=48)
            .map(|i| center + RADIUS * direction(from + (to - from) * f64::from(i) / 48.0))
            .collect();
        painter.line(points, egui::Stroke::new(4.0, color));
    };
    arc(min, max, STEP_OFF_ALTERNATE);
    // Knobs that go both ways from zero fill from there.
    if value != 0.0 {
        arc(0.0, value, ACCENT);
    }
    painter.circle_filled(center, RADIUS - 6.0, STEP_OFF);
    painter.line_segment(
        [
            center + 8.0 * direction(value),
            center + (RADIUS - 7.0) * direction(value),
        ],
        egui::Stroke::new(2.0, PLAYHEAD),
    );
    turned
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

/// Takes Space away from egui, which would otherwise also press whichever
/// button was last clicked. Holding the key down counts once.
fn space_pressed(ui: &Ui) -> bool {
    ui.input_mut(|input| {
        let mut fresh = false;
        input.events.retain(|event| match event {
            egui::Event::Key {
                key: Key::Space,
                pressed,
                repeat,
                ..
            } => {
                fresh |= *pressed && !*repeat;
                false
            }
            _ => true,
        });
        fresh
    })
}

/// The keys that have just gone down. Holding a key counts once, and shortcuts
/// such as Cmd+S don't count.
fn keys_pressed(ui: &Ui) -> Vec<Key> {
    ui.input(|input| {
        let pressed = |event: &egui::Event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if !(modifiers.command || modifiers.ctrl || modifiers.alt) => Some(*key),
            _ => None,
        };
        input.events.iter().filter_map(pressed).collect()
    })
}
