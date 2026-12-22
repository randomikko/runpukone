//! Draws the core's state and turns clicks and keys into actions.

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, DragValue, FontId, Key, Rect, Response, RichText,
    Role, Sense, Ui, Vec2, WidgetInfo, vec2,
};
use runpukone_core::{
    Action, Controller, STEPS, SWING_RANGE, Step, TEMPO_RANGE, TRACKS, VELOCITY_RANGE,
};

use crate::audio::AudioOutput;

pub const WINDOW_SIZE: Vec2 = vec2(960.0, 488.0);

const PANEL: Color32 = Color32::from_rgb(0x17, 0x18, 0x1b);
const STEP_OFF: Color32 = Color32::from_rgb(0x2b, 0x2d, 0x32);
/// Beats 2 and 4 are a little lighter, so the bar can be read at a glance.
const STEP_OFF_ALTERNATE: Color32 = Color32::from_rgb(0x38, 0x3b, 0x41);
const PLAYHEAD: Color32 = Color32::from_rgb(0xf2, 0xf0, 0xea);
const TEXT: Color32 = Color32::from_rgb(0xc9, 0xc8, 0xc3);
const TEXT_DIM: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x88);
const ACCENT: Color32 = Color32::from_rgb(0xff, 0x6a, 0x2b);
/// The part of a step above its velocity.
const ACCENT_DIM: Color32 = Color32::from_rgb(0x70, 0x3a, 0x22);

const GAP: f32 = 6.0;
const LENGTH_WIDTH: f32 = 44.0;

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

pub struct App {
    controller: Controller,
    output: AudioOutput,
    pressed: Option<PressedStep>,
}

/// A step that the mouse button is being held down on.
struct PressedStep {
    track: usize,
    step: usize,
    /// As it was before the press.
    before: Step,
    /// Where the pointer went down.
    y: f32,
    /// Whether the pointer has moved far enough to set the velocity.
    dragged: bool,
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
            pressed: None,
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
            ui.add_space(16.0);
            let mut swing = self.controller.state().swing;
            let slider = egui::Slider::new(&mut swing, SWING_RANGE)
                .text("Swing")
                .suffix("%")
                .step_by(1.0)
                .fixed_decimals(0);
            if ui.add(slider).changed() {
                self.controller.apply(Action::SetSwing(swing));
            }
            let dropouts = self.output.dropouts();
            if dropouts > 0 {
                ui.label(format!("Dropouts: {dropouts}"));
            }
            if let Some(problem) = self.output.problem() {
                // Cut short if need be, so that it doesn't push the grid wider
                // than the window. Hovering shows all of it.
                let problem = RichText::new(problem).color(ACCENT);
                ui.add(egui::Label::new(problem).truncate());
            }
        });
    }

    fn track(&mut self, ui: &mut Ui, track: usize) {
        const KEY_WIDTH: f32 = 16.0;
        const NAME_WIDTH: f32 = 76.0;
        const STEP_HEIGHT: f32 = 40.0;
        let (name, key) = VOICES[track];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(vec2(KEY_WIDTH, STEP_HEIGHT), left, |ui| {
                ui.set_min_width(KEY_WIDTH);
                ui.colored_label(TEXT_DIM, key.name());
            });
            ui.allocate_ui_with_layout(vec2(NAME_WIDTH, STEP_HEIGHT), left, |ui| {
                ui.set_min_width(NAME_WIDTH);
                ui.label(name);
            });
            let steps_width = ui.available_width() - LENGTH_WIDTH - GAP * STEPS as f32;
            let width = steps_width / STEPS as f32;
            for step in 0..STEPS {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(width, STEP_HEIGHT), Sense::click_and_drag());
                self.edit_step(ui, &response, track, step);
                let state = self.controller.state();
                let Step { on, velocity } = state.pattern.tracks[track].steps[step];
                let dragged = self
                    .pressed
                    .as_ref()
                    .is_some_and(|p| p.dragged && (p.track, p.step) == (track, step));
                response.widget_info(|| {
                    let label = format!("{name} step {}", step + 1);
                    WidgetInfo::selected(Role::CheckBox, true, on, label)
                });
                let look = StepLook {
                    on,
                    velocity,
                    alternate: step / 4 % 2 == 1,
                    active: step < state.pattern.tracks[track].length,
                    playing: state.playheads.is_some_and(|at| at[track] == step),
                    show_velocity: dragged,
                };
                draw_step(ui, rect, &look);
                if on {
                    response.on_hover_cursor(CursorIcon::ResizeVertical);
                }
            }
            let mut length = self.controller.state().pattern.tracks[track].length;
            let value = DragValue::new(&mut length).range(1..=STEPS).speed(0.1);
            let response = ui
                .add_sized([LENGTH_WIDTH, 24.0], value)
                .on_hover_text(format!("{name} track length"));
            if response.changed() {
                self.controller
                    .apply(Action::SetTrackLength { track, length });
            }
        });
    }

    /// A press turns a step on at once, like a hardware pad. Dragging up or
    /// down from there sets the velocity, so a step that is already on waits
    /// for the release before it turns off.
    fn edit_step(&mut self, ui: &Ui, response: &Response, track: usize, step: usize) {
        /// Points the pointer may wander during a click.
        const SLACK: f32 = 4.0;
        const VELOCITY_PER_POINT: f32 = 1.0;
        let (pressed, down, pointer) = ui.input(|input| {
            let pointer = &input.pointer;
            let (pressed, down) = (pointer.primary_pressed(), pointer.primary_down());
            (pressed, down, pointer.interact_pos())
        });
        if pressed
            && response.is_pointer_button_down_on()
            && let Some(pointer) = pointer
        {
            let before = self.controller.state().pattern.tracks[track].steps[step];
            if !before.on {
                self.controller.apply(Action::ToggleStep { track, step });
            }
            self.pressed = Some(PressedStep {
                track,
                step,
                before,
                y: pointer.y,
                dragged: false,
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
        if down {
            let up = pointer.map_or(0.0, |pointer| press.y - pointer.y);
            press.dragged |= up.abs() > SLACK;
            if press.dragged {
                let (min, max) = (*VELOCITY_RANGE.start(), *VELOCITY_RANGE.end());
                let velocity = f32::from(press.before.velocity) + up * VELOCITY_PER_POINT;
                let velocity = velocity.round().clamp(min.into(), max.into()) as u8;
                if velocity != self.controller.state().pattern.tracks[track].steps[step].velocity {
                    self.controller.apply(Action::SetVelocity {
                        track,
                        step,
                        velocity,
                    });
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

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.follow_playback();
        if space_pressed(ui) {
            self.toggle_play();
        }
        for track in voices_pressed(ui) {
            self.controller.apply(Action::PlayVoice { track });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL).inner_margin(20.0))
            .show(ui, |ui| {
                self.transport(ui);
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    let right = egui::Layout::right_to_left(Align::Center);
                    ui.with_layout(right, |ui| ui.colored_label(TEXT_DIM, "Length"));
                });
                for track in 0..TRACKS {
                    self.track(ui, track);
                }
            });
        if self.controller.state().playing {
            ui.ctx().request_repaint();
        }
    }
}

struct StepLook {
    on: bool,
    velocity: u8,
    alternate: bool,
    /// Whether the step is within the track length.
    active: bool,
    playing: bool,
    show_velocity: bool,
}

fn draw_step(ui: &Ui, rect: Rect, look: &StepLook) {
    const INACTIVE_OPACITY: f32 = 0.3;
    const CORNERS: f32 = 4.0;
    let shade = |color: Color32| match look.active {
        true => color,
        false => PANEL.lerp_to_gamma(color, INACTIVE_OPACITY),
    };
    let painter = ui.painter();
    let background = match (look.on, look.alternate) {
        (true, _) => ACCENT_DIM,
        (false, false) => STEP_OFF,
        (false, true) => STEP_OFF_ALTERNATE,
    };
    painter.rect_filled(rect, CORNERS, shade(background));
    if look.on {
        // The higher the velocity, the fuller the step.
        let fullness = f32::from(look.velocity) / f32::from(*VELOCITY_RANGE.end());
        let mut full = rect;
        full.set_top(rect.bottom() - rect.height() * fullness);
        painter
            .with_clip_rect(full.intersect(painter.clip_rect()))
            .rect_filled(rect, CORNERS, shade(ACCENT));
    }
    if look.show_velocity {
        let (at, font) = (rect.center(), FontId::proportional(15.0));
        painter.text(at, Align2::CENTER_CENTER, look.velocity, font, PLAYHEAD);
    }
    if look.playing {
        let stroke = egui::Stroke::new(2.0, PLAYHEAD);
        painter.rect_stroke(rect, CORNERS, stroke, egui::StrokeKind::Inside);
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

/// The tracks whose voice keys have just gone down. Holding a key counts once,
/// and shortcuts such as Cmd+S don't play anything.
fn voices_pressed(ui: &Ui) -> Vec<usize> {
    ui.input(|input| {
        let pressed = input.events.iter().filter_map(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if !(modifiers.command || modifiers.ctrl || modifiers.alt) => Some(*key),
            _ => None,
        });
        pressed
            .filter_map(|key| VOICES.iter().position(|(_, voice_key)| *voice_key == key))
            .collect()
    })
}
