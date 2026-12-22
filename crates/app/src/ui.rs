//! Draws the core's state and turns clicks and keys into actions.

use eframe::egui::{self, Color32, Key, Rect, Role, Sense, Ui, Vec2, WidgetInfo, vec2};
use runpukone_core::{Action, Controller, STEPS, TEMPO_RANGE, TRACKS, new_core};

use crate::audio::AudioOutput;

pub const WINDOW_SIZE: Vec2 = vec2(960.0, 476.0);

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

pub struct App {
    controller: Controller,
    output: Option<AudioOutput>,
    problem: Option<String>,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|style| {
            style.visuals.panel_fill = PANEL;
            style.visuals.override_text_color = Some(TEXT);
            style.visuals.selection.bg_fill = ACCENT;
        });
        match AudioOutput::open() {
            Ok((output, controller)) => Self {
                controller,
                output: Some(output),
                problem: None,
            },
            // Without sound the grid can still be edited.
            Err(problem) => Self {
                controller: new_core(48_000.0).0,
                output: None,
                problem: Some(problem),
            },
        }
    }

    fn follow_playback(&mut self) {
        if let Some(output) = &mut self.output {
            self.controller.update(output.heard_frame());
            self.controller.take_hits();
            if let Some(problem) = output.take_error() {
                self.problem = Some(problem);
            }
        }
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
            if let Some(dropouts) = self.output.as_ref().map(AudioOutput::dropouts)
                && dropouts > 0
            {
                ui.label(format!("Dropouts: {dropouts}"));
            }
            if let Some(problem) = &self.problem {
                ui.colored_label(ACCENT, problem);
            }
        });
    }

    fn track(&mut self, ui: &mut Ui, track: usize) {
        const KEY_WIDTH: f32 = 16.0;
        const NAME_WIDTH: f32 = 76.0;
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
            ui.allocate_ui_with_layout(vec2(NAME_WIDTH, STEP_HEIGHT), left, |ui| {
                ui.set_min_width(NAME_WIDTH);
                ui.label(name);
            });
            let width = (ui.available_width() - GAP * (STEPS - 1) as f32) / STEPS as f32;
            for step in 0..STEPS {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(width, STEP_HEIGHT), Sense::click());
                // Acts on press rather than release, like a hardware pad.
                if response.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed()) {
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
                ui.add_space(20.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                for track in 0..TRACKS {
                    self.track(ui, track);
                }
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
