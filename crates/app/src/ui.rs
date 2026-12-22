//! Draws the core's state and turns clicks and keys into actions.

mod effects;

use std::ops::RangeInclusive;
use std::path::Path;
use std::time::Duration;

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, DragValue, FontId, Id, Key, Rect, Response, RichText,
    Role, Sense, Ui, Vec2, WidgetInfo, vec2,
};
use runpukone_core::{
    Action, Autosave, Controller, DRIVE_RANGE, Knob, PATTERNS, PROBABILITY_RANGE, RATCHET_RANGE,
    STEPS, SWING_RANGE, Step, TEMPO_RANGE, TRACK_NAMES, TRACKS, VELOCITY_RANGE,
};

use crate::audio::AudioOutput;
use crate::export::Exporter;
use crate::files::{Files, Request};
use crate::quit;

pub const WINDOW_SIZE: Vec2 = vec2(960.0, 738.0);

pub const PANEL: Color32 = Color32::from_rgb(0x17, 0x18, 0x1b);
const STEP_OFF: Color32 = Color32::from_rgb(0x2b, 0x2d, 0x32);
/// Beats 2 and 4 are a little lighter, so the bar can be read at a glance.
const STEP_OFF_ALTERNATE: Color32 = Color32::from_rgb(0x38, 0x3b, 0x41);
pub const PLAYHEAD: Color32 = Color32::from_rgb(0xf2, 0xf0, 0xea);
const TEXT: Color32 = Color32::from_rgb(0xc9, 0xc8, 0xc3);
const TEXT_DIM: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x88);
pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0x6a, 0x2b);
/// The part of a step above its velocity.
const ACCENT_DIM: Color32 = Color32::from_rgb(0x70, 0x3a, 0x22);

const GAP: f32 = 6.0;
const LENGTH_WIDTH: f32 = 44.0;

/// Each track's name and the key that plays its voice.
const VOICES: [(&str, Key); TRACKS] = [
    (TRACK_NAMES[0], Key::A),
    (TRACK_NAMES[1], Key::S),
    (TRACK_NAMES[2], Key::D),
    (TRACK_NAMES[3], Key::F),
    (TRACK_NAMES[4], Key::G),
    (TRACK_NAMES[5], Key::H),
    (TRACK_NAMES[6], Key::J),
    (TRACK_NAMES[7], Key::K),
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
    files: Files,
    exporter: Exporter,
    title: String,
    /// The track whose knobs are shown.
    selected: usize,
    pressed: Option<PressedStep>,
    /// What dragging a step up or down sets.
    drag_sets: StepValue,
    /// The number field that was being typed into in the last frame.
    typing: Option<Id>,
    /// Whether an undo step is being made.
    editing: bool,
    notice: Option<Notice>,
}

/// Tells about something that can't be seen on the grid.
struct Notice {
    text: String,
    /// When to stop showing it, in egui's time.
    until: f64,
}

/// A step that the mouse button is being held down on.
struct PressedStep {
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

impl App {
    /// Copies of unsaved work are kept in `recovery_folder`.
    pub fn new(ctx: &egui::Context, recovery_folder: &Path) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|style| {
            style.visuals.panel_fill = PANEL;
            style.visuals.override_text_color = Some(TEXT);
            style.visuals.selection.bg_fill = ACCENT;
        });
        let repaint = ctx.clone();
        let (output, mut controller) = AudioOutput::start(move || repaint.request_repaint());
        controller.load_demo();
        let repaint = ctx.clone();
        let autosave = Autosave::start(recovery_folder, move || repaint.request_repaint());
        quit::watch(ctx);
        Self {
            controller,
            output,
            files: Files::new(autosave),
            exporter: Exporter::default(),
            title: String::new(),
            selected: 0,
            pressed: None,
            drag_sets: StepValue::Velocity,
            typing: None,
            editing: false,
            notice: None,
        }
    }

    /// Everything done in one frame is one undo step, and [`Self::end_edit`]
    /// lets it go on for longer. Asking in every frame what is held down, and
    /// not waiting for a drag to report its end, means that no end is missed.
    fn begin_edit(&mut self, ui: &Ui) {
        let pressed = ui.input(|input| input.pointer.primary_pressed());
        if pressed {
            // Normally gone already, unless its release was never reported.
            self.pressed = None;
        }
        if pressed || !self.editing {
            self.controller.apply(Action::BeginEdit);
            self.editing = true;
        }
    }

    /// Ends the undo step, unless a mouse button or an arrow key, which moves a
    /// slider, is held down, or a number is being typed.
    fn end_edit(&mut self, ui: &Ui) {
        const ARROWS: [Key; 4] = [
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
        ];
        let typing = ui
            .ctx()
            .text_edit_focused()
            .then(|| ui.memory(|memory| memory.focused()))
            .flatten();
        let same_field = typing.is_some() && (self.typing.is_none() || self.typing == typing);
        self.typing = typing;
        let held = ui.input(|input| {
            input.pointer.any_down() || ARROWS.iter().any(|&arrow| input.key_down(arrow))
        });
        if !same_field && !held {
            self.controller.apply(Action::EndEdit);
            self.editing = false;
        }
    }

    /// Ends any drag, though the mouse button may still be down.
    fn let_go(&mut self, ui: &Ui) {
        ui.ctx().stop_dragging();
        if let Some(press) = &mut self.pressed {
            press.dragged = false;
            press.over = true;
        }
    }

    fn follow_playback(&mut self) {
        self.controller.update(self.output.heard_frame());
        self.controller.take_hits();
    }

    /// Has unsaved changes copied, tells the Mac about them and shows them in the
    /// window's title.
    fn follow_changes(&mut self, ctx: &egui::Context) {
        self.files.autosave(&self.controller);
        quit::set_unsaved_changes(self.controller.has_unsaved_changes());
        let title = self.files.window_title(&self.controller);
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// Plays voices and selects tracks.
    fn take_keys(&mut self, ui: &Ui) {
        if space_pressed(ui) {
            self.toggle_play();
        }
        for (key, shift) in keys_pressed(ui) {
            if let Some(track) = VOICES.iter().position(|(_, voice_key)| *voice_key == key) {
                self.controller.apply(if shift {
                    Action::PlayAccent { track }
                } else {
                    Action::PlayVoice { track }
                });
            }
            // Digits may also be on their way to a number being typed.
            if let Some(track) = SELECT_KEYS.iter().position(|select_key| *select_key == key)
                && !ui.ctx().text_edit_focused()
            {
                self.selected = track;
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
            self.record_button(ui);
            ui.add_space(16.0);
            let mut tempo = self.controller.state().project.tempo;
            let slider = egui::Slider::new(&mut tempo, TEMPO_RANGE)
                .text("Tempo")
                .suffix(" BPM")
                .fixed_decimals(1);
            if ui.add(slider).changed() {
                self.controller.apply(Action::SetTempo(tempo));
            }
            ui.add_space(16.0);
            let mut swing = self.controller.state().project.swing;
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
            let problems = [self.output.problem(), self.files.autosave_problem()];
            let problems: Vec<_> = problems.into_iter().flatten().collect();
            if !problems.is_empty() {
                // Cut short if need be, so that it doesn't push the grid wider
                // than the window. Hovering shows all of it.
                let problem = RichText::new(problems.join(". ")).color(ACCENT);
                ui.add(egui::Label::new(problem).truncate());
            }
        });
    }

    /// Lit up while recording is on.
    fn record_button(&mut self, ui: &mut Ui) {
        let on = self.controller.state().recording;
        let (rect, response) = ui.allocate_exact_size(vec2(88.0, 28.0), Sense::click());
        if response.clicked() {
            self.controller.apply(Action::ToggleRecording);
        }
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, "Record"));
        let (fill, dot, text) = match on {
            true => (ACCENT, PANEL, PANEL),
            false => (STEP_OFF, ACCENT, TEXT),
        };
        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, fill);
        painter.circle_filled(rect.left_center() + vec2(16.0, 0.0), 5.0, dot);
        painter.text(
            rect.left_center() + vec2(28.0, 0.0),
            Align2::LEFT_CENTER,
            "Record",
            FontId::proportional(14.0),
            text,
        );
    }

    /// The 16 patterns: the one that is shown is lit, the playing one has a
    /// triangle, and the queued one is outlined.
    fn patterns(&mut self, ui: &mut Ui) {
        const SIZE: Vec2 = vec2(30.0, 28.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            ui.set_min_height(SIZE.y);
            ui.colored_label(TEXT_DIM, "Pattern");
            for pattern in 0..PATTERNS {
                let (rect, response) = ui.allocate_exact_size(SIZE, Sense::click());
                if pressed_or_clicked(ui, &response) {
                    self.controller
                        .apply(match self.controller.state().following {
                            true => Action::ChoosePattern(pattern),
                            false => Action::ShowPattern(pattern),
                        });
                    self.notice = None;
                }
                let state = self.controller.state();
                let look = PatternLook {
                    shown: state.pattern == pattern,
                    playing: state.playing_pattern == Some(pattern),
                    queued: state.queued == Some(pattern),
                };
                let mut label = format!("Pattern {}", pattern + 1);
                if look.playing {
                    label += ", playing";
                }
                if look.queued {
                    label += ", queued";
                }
                response.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, true, look.shown, &label)
                });
                draw_pattern(ui, rect, pattern, &look);
            }
            ui.add_space(GAP);
            self.pattern_clicks(ui);
            let right = egui::Layout::right_to_left(Align::Center);
            ui.with_layout(right, |ui| self.exporter.show_button(ui, &self.controller));
        });
    }

    /// Chooses what clicking a pattern does.
    fn pattern_clicks(&mut self, ui: &mut Ui) {
        let shown = self.controller.state().pattern;
        for (name, following, action, label, help) in [
            (
                "Play",
                true,
                Action::FollowPlayback,
                "Clicking a pattern plays it",
                "Click a pattern to play it from the next bar on. \
                 The grid shows what is playing.",
            ),
            (
                "Edit",
                false,
                Action::ShowPattern(shown),
                "Clicking a pattern edits it",
                "Click a pattern to edit it while another one plays.",
            ),
        ] {
            let chosen = self.controller.state().following == following;
            let (rect, response) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
            if pressed_or_clicked(ui, &response) && !chosen {
                self.controller.apply(action);
                self.notice = None;
            }
            response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, label));
            draw_switch(ui, rect, name, chosen);
            response.on_hover_text(help);
        }
    }

    /// Says what is playing, or where recorded hits go, if that isn't the
    /// pattern on the grid.
    fn elsewhere(&self, ui: &mut Ui) {
        let state = self.controller.state();
        let Some(playing) = state.playing_pattern else {
            return;
        };
        if playing == state.pattern {
            return;
        }
        let number = playing + 1;
        if state.recording {
            ui.colored_label(ACCENT, format!("Recording goes to pattern {number}"));
        } else {
            ui.label(format!("Pattern {number} is playing"));
        }
        ui.add_space(GAP);
    }

    /// Shows a text above the grid for a while.
    fn notify(&mut self, ui: &Ui, text: String) {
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
            ui.add(egui::Label::new(RichText::new(&notice.text).color(ACCENT)).truncate());
            let left = Duration::from_secs_f64(notice.until - now);
            ui.ctx().request_repaint_after(left);
        }
    }

    /// Undoes or redoes, and says so if that changed a pattern that isn't shown.
    fn undo_or_redo(&mut self, ui: &Ui, action: Action) {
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

    fn track(&mut self, ui: &mut Ui, track: usize) {
        const KEY_WIDTH: f32 = 16.0;
        const NAME_WIDTH: f32 = 86.0;
        const SWITCH_WIDTH: f32 = 24.0;
        const STEP_HEIGHT: f32 = 40.0;
        let (name, key) = VOICES[track];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(vec2(KEY_WIDTH, STEP_HEIGHT), left, |ui| {
                ui.set_min_width(KEY_WIDTH);
                ui.colored_label(TEXT_DIM, key.name());
            });
            let silencing = self.controller.state().project.silencing;
            let selected = track == self.selected;
            let (rect, response) =
                ui.allocate_exact_size(vec2(NAME_WIDTH, STEP_HEIGHT), Sense::click());
            if response.clicked() {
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
                if response.clicked() {
                    self.controller.apply(action);
                }
                response.widget_info(|| {
                    WidgetInfo::selected(Role::CheckBox, true, on, format!("{what} {name}"))
                });
                draw_switch(ui, rect, letter, on);
            }
            let steps_width = ui.available_width() - LENGTH_WIDTH - GAP * STEPS as f32;
            let width = steps_width / STEPS as f32;
            for step in 0..STEPS {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(width, STEP_HEIGHT), Sense::click_and_drag());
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
                let look = StepLook {
                    step: settings,
                    alternate: step / 4 % 2 == 1,
                    active: step < state.shown_pattern().tracks[track].length,
                    playing: state.playheads.is_some_and(|at| at[track] == step),
                    shown: dragged.then_some(self.drag_sets),
                };
                draw_step(ui, rect, &look);
                if on {
                    response.on_hover_cursor(CursorIcon::ResizeVertical);
                }
            }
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
    }

    /// Chooses what dragging a step sets.
    fn step_values(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.set_min_height(24.0);
        ui.colored_label(TEXT_DIM, "Drag steps to set");
        for (what, name) in [
            (StepValue::Velocity, "Velocity"),
            (StepValue::Probability, "Probability"),
            (StepValue::Ratchet, "Ratchet"),
        ] {
            let chosen = self.drag_sets == what;
            let (rect, response) = ui.allocate_exact_size(vec2(84.0, 24.0), Sense::click());
            if response.clicked() {
                self.drag_sets = what;
            }
            response.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, chosen, format!("Drag sets {name}"))
            });
            draw_switch(ui, rect, name, chosen);
        }
    }

    /// The knobs of the selected track.
    fn knobs(&mut self, ui: &mut Ui) {
        let track = self.selected;
        let name = VOICES[track].0;
        // Its own id for each track, so that a drag ends if another track is
        // selected in the middle of it.
        ui.push_id(track, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                let (rect, _) = ui.allocate_exact_size(vec2(108.0, KNOB_SIZE.y), Sense::hover());
                ui.painter().text(
                    rect.left_center(),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(18.0),
                    PLAYHEAD,
                );
                for &knob in Knob::of(track) {
                    let value = self.controller.state().project.kit.get(track, knob);
                    if let Some(value) = turn_knob(ui, name, knob, value) {
                        self.controller
                            .apply(Action::SetKnob { track, knob, value });
                    }
                }
            });
        });
    }

    /// The knobs of the whole beat, at the right.
    fn master_knobs(&mut self, ui: &mut Ui) {
        let dial = Dial {
            name: "Master drive",
            label: "Master drive",
            range: DRIVE_RANGE,
            default: 0.0,
            show: &|value| value.round().to_string(),
        };
        let drive = self.controller.state().project.effects.drive;
        let right = egui::Layout::right_to_left(Align::Center);
        let turned = ui.with_layout(right, |ui| turn_dial(ui, &dial, drive));
        if let Some(drive) = turned.inner {
            self.controller.apply(Action::SetDrive(drive));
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
            press.dragged = false;
            press.over = true;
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

impl eframe::App for App {
    /// Runs before every [`Self::ui`], and also while the window can't be seen.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.files.follow_dialog(&mut self.controller, ctx, frame);
        self.exporter
            .follow_dialog(&self.controller, &self.files, ctx);
        self.files.handle_closing(&mut self.controller, ctx, frame);
        if quit::was_refused() {
            self.files
                .request(Request::Quit, &mut self.controller, ctx, frame);
        }
        self.follow_changes(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.follow_playback();
        self.begin_edit(ui);
        // Undo and requests are taken out before the widgets are drawn, but
        // applied after they have handled what came before.
        let mut undo_keys = undo_keys_pressed(ui);
        let mut request = None;
        let was_asking = self.files.is_asking();
        if self.files.is_asking() || self.exporter.is_asking() {
            undo_keys.clear();
        } else {
            self.take_keys(ui);
            request = request_made(ui);
        }
        if request.is_some() {
            // A number being typed belongs to the project as it is now.
            ui.memory_mut(|memory| memory.stop_text_input());
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL).inner_margin(20.0))
            .show(ui, |ui| {
                self.transport(ui);
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                self.patterns(ui);
                ui.horizontal(|ui| {
                    self.step_values(ui);
                    ui.add_space(GAP);
                    let right = egui::Layout::right_to_left(Align::Center);
                    ui.with_layout(right, |ui| {
                        ui.colored_label(TEXT_DIM, "Length");
                        let left = egui::Layout::left_to_right(Align::Center);
                        ui.with_layout(left, |ui| {
                            self.elsewhere(ui);
                            self.show_notice(ui);
                        });
                    });
                });
                for track in 0..TRACKS {
                    self.track(ui, track);
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    self.knobs(ui);
                    self.master_knobs(ui);
                });
                self.effects(ui);
            });
        let lost_focus = |input: &egui::InputState| {
            let mut events = input.events.iter();
            events.any(|event| *event == egui::Event::WindowFocused(false))
        };
        if !undo_keys.is_empty() || request.is_some() || ui.input(lost_focus) {
            // Or the next movement would bring the undone change back, or change
            // a project that has just been opened. And if the window loses
            // focus, the release may never be reported.
            self.let_go(ui);
            ui.ctx().request_repaint();
        }
        for action in undo_keys {
            self.undo_or_redo(ui, action);
        }
        if let Some(request) = request {
            self.files
                .request(request, &mut self.controller, ui.ctx(), frame);
        }
        if let Some(news) = self.exporter.take_news(&mut self.files) {
            self.notify(ui, news);
        }
        if !was_asking && self.files.is_asking() {
            // Whatever is held down or being typed ends, so that the keys answer
            // the question.
            self.let_go(ui);
            ui.memory_mut(|memory| memory.stop_text_input());
        }
        if !self.files.is_asking() {
            self.exporter.show_choices(ui.ctx(), frame);
        }
        self.files
            .show_message(&mut self.controller, ui.ctx(), frame);
        self.end_edit(ui);
        self.follow_changes(ui.ctx());
        if self.controller.state().playing {
            ui.ctx().request_repaint();
        }
    }

    /// Runs on every normal quit, but not after a crash.
    fn on_exit(&mut self) {
        self.files.finish();
        self.exporter.finish();
    }
}

/// A number that a step holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StepValue {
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
    playing: bool,
    /// The value being dragged, shown as a number.
    shown: Option<StepValue>,
}

fn draw_step(ui: &Ui, rect: Rect, look: &StepLook) {
    const INACTIVE_OPACITY: f32 = 0.3;
    const CORNERS: f32 = 4.0;
    let shade = |color: Color32| match look.active {
        true => color,
        false => PANEL.lerp_to_gamma(color, INACTIVE_OPACITY),
    };
    let painter = ui.painter();
    let background = match (look.step.on, look.alternate) {
        (true, _) => ACCENT_DIM,
        (false, false) => STEP_OFF,
        (false, true) => STEP_OFF_ALTERNATE,
    };
    painter.rect_filled(rect, CORNERS, shade(background));
    if look.step.on {
        // The higher the velocity, the fuller the step.
        let fullness = f32::from(look.step.velocity) / f32::from(*VELOCITY_RANGE.end());
        let mut full = rect;
        full.set_top(rect.bottom() - rect.height() * fullness);
        painter
            .with_clip_rect(full.intersect(painter.clip_rect()))
            .rect_filled(rect, CORNERS, shade(ACCENT));
        // Cut into as many slices as the ratchet has hits.
        let hits = look.step.ratchet;
        for cut in 1..hits {
            let x = rect.left() + rect.width() * f32::from(cut) / f32::from(hits);
            painter.vline(x, rect.y_range(), egui::Stroke::new(2.0, PANEL));
        }
    }
    let label = |value: StepValue, at: Align2, size: f32| {
        let text = value.text(value.of(&look.step));
        let galley = painter.layout_no_wrap(text, FontId::proportional(size), PLAYHEAD);
        let place = at.align_size_within_rect(galley.size() + vec2(4.0, 0.0), rect.shrink(2.0));
        painter.rect_filled(place, 3.0, PANEL);
        let color = shade(PLAYHEAD);
        painter.galley_with_override_text_color(place.min + vec2(2.0, 0.0), galley, color);
    };
    if let Some(value) = look.shown {
        label(value, Align2::CENTER_CENTER, 15.0);
    } else if look.step.on && look.step.probability < *PROBABILITY_RANGE.end() {
        label(StepValue::Probability, Align2::CENTER_BOTTOM, 11.0);
    }
    if look.playing {
        let stroke = egui::Stroke::new(2.0, PLAYHEAD);
        painter.rect_stroke(rect, CORNERS, stroke, egui::StrokeKind::Inside);
    }
}

struct PatternLook {
    shown: bool,
    playing: bool,
    queued: bool,
}

fn draw_pattern(ui: &Ui, rect: Rect, pattern: usize, look: &PatternLook) {
    const CORNERS: f32 = 4.0;
    let (fill, text) = match (look.shown, look.queued) {
        (true, _) => (ACCENT, PANEL),
        (false, true) => (STEP_OFF, ACCENT),
        (false, false) => (STEP_OFF, TEXT),
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CORNERS, fill);
    if look.queued {
        // Set in from the edge if the button is lit, so that it can be seen.
        let (rect, color) = match look.shown {
            true => (rect.shrink(2.0), PANEL),
            false => (rect, ACCENT),
        };
        let stroke = egui::Stroke::new(2.0, color);
        painter.rect_stroke(rect, CORNERS, stroke, egui::StrokeKind::Inside);
    }
    let mut center = rect.center();
    if look.playing {
        // Beside the number, which makes room for it.
        center.x += 5.0;
        let left = rect.left_center() + vec2(5.0, 0.0);
        let corners = [vec2(0.0, -4.5), vec2(7.0, 0.0), vec2(0.0, 4.5)];
        let color = if look.shown { PANEL } else { PLAYHEAD };
        painter.add(egui::Shape::convex_polygon(
            corners.map(|corner| left + corner).to_vec(),
            color,
            egui::Stroke::NONE,
        ));
    }
    let font = FontId::proportional(13.0);
    painter.text(center, Align2::CENTER_CENTER, pattern + 1, font, text);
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

const KNOB_SIZE: Vec2 = vec2(92.0, 88.0);

/// What a knob shows and how far it turns.
struct Dial<'a> {
    name: &'a str,
    /// Its full name, for screen readers.
    label: &'a str,
    range: RangeInclusive<f64>,
    default: f64,
    show: &'a dyn Fn(f64) -> String,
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
    };
    turn_dial(ui, &dial, value)
}

/// Draws a knob and returns its new value if it was turned: by dragging up or
/// down, or by double-clicking to go back to the default.
fn turn_dial(ui: &mut Ui, dial: &Dial, value: f64) -> Option<f64> {
    /// How far to drag from one end of the range to the other.
    const TRAVEL: f64 = 160.0;
    const RADIUS: f32 = 24.0;
    let (min, max) = dial.range.clone().into_inner();
    let (rect, response) = ui.allocate_exact_size(KNOB_SIZE, Sense::click_and_drag());
    let response = response.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    let turned = if response.double_clicked() {
        Some(dial.default)
    } else {
        let dragged = -f64::from(response.drag_delta().y) / TRAVEL * (max - min);
        (dragged != 0.0).then(|| (value + dragged).clamp(min, max))
    };
    let value = turned.unwrap_or(value);
    response.widget_info(|| WidgetInfo::slider(true, value, dial.label));

    let painter = ui.painter();
    let center = rect.center();
    let font = FontId::proportional(13.0);
    painter.text(
        rect.center_top(),
        Align2::CENTER_TOP,
        dial.name,
        font.clone(),
        TEXT_DIM,
    );
    painter.text(
        rect.center_bottom(),
        Align2::CENTER_BOTTOM,
        (dial.show)(value),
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

/// Whether a button has been pressed with the mouse, or clicked by other means.
/// For what depends on the pattern being heard, which might change between the
/// press and the release.
fn pressed_or_clicked(ui: &Ui, response: &Response) -> bool {
    let pressed = ui.input(|input| input.pointer.primary_pressed());
    (pressed && response.is_pointer_button_down_on()) || response.clicked()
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

/// What a shortcut that has just been pressed asks for.
fn request_made(ui: &Ui) -> Option<Request> {
    ui.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if modifiers.command && !modifiers.ctrl && !modifiers.alt => {
                match (key, modifiers.shift) {
                    (Key::N, false) => Some(Request::New),
                    (Key::O, false) => Some(Request::Open),
                    (Key::S, false) => Some(Request::Save),
                    (Key::S, true) => Some(Request::SaveAs),
                    _ => None,
                }
            }
            _ => None,
        })
    })
}

/// Takes Cmd+Z and Shift+Cmd+Z away from egui, whose number fields would
/// otherwise undo their text by themselves. Holding the keys down repeats.
fn undo_keys_pressed(ui: &Ui) -> Vec<Action> {
    ui.input_mut(|input| {
        let mut actions = Vec::new();
        input.events.retain(|event| match event {
            egui::Event::Key {
                key: Key::Z,
                pressed: true,
                modifiers,
                ..
            } if modifiers.command && !modifiers.alt => {
                actions.push(if modifiers.shift {
                    Action::Redo
                } else {
                    Action::Undo
                });
                false
            }
            _ => true,
        });
        actions
    })
}

/// The keys that have just gone down, and whether Shift was held. Holding a key counts once, and shortcuts
/// such as Cmd+S don't count.
fn keys_pressed(ui: &Ui) -> Vec<(Key, bool)> {
    ui.input(|input| {
        let pressed = |event: &egui::Event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if !(modifiers.command || modifiers.ctrl || modifiers.alt) => {
                Some((*key, modifiers.shift))
            }
            _ => None,
        };
        input.events.iter().filter_map(pressed).collect()
    })
}
