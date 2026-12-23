//! Draws the core's state and turns clicks and keys into actions.
//!
//! The parts of the window are in modules of their own, from the top down:
//! `transport`, `patterns`, `status`, `grid`, `knobs` and `effects`. How things
//! look is in `look`, and what the keys do in `keys`.

mod effects;
mod grid;
mod keys;
mod knobs;
mod light;
pub mod look;
mod patterns;
mod status;
mod transport;

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::text_edit::TextEditState;
use eframe::egui::{self, Id, Key, Margin, Rect, Ui, Vec2, vec2};
use runpukone_core::{Action, Autosave, Controller, TRACKS};

use crate::audio::AudioOutput;
use crate::export::Exporter;
use crate::files::{Files, Request, Surroundings};
use crate::kits::KitLoader;
use crate::platform::{self, quit};
use crate::samples::{self, SampleLoader};
use effects::EFFECTS_HEIGHT;
use grid::{PressedStep, StepValue};
use keys::{MenuChoice, request_made, undo_keys_pressed};
use knobs::TRACK_PANEL_HEIGHT;
use look::{GAP, PANEL};
use status::{FOOTER_HEIGHT, Notice};

/// Fits a 13-inch MacBook with the Dock showing.
pub const WINDOW_SIZE: Vec2 = vec2(960.0, 738.0);
/// The shortest time between two copies of unsaved work.
const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(2);
/// The shortest time between two frames during playback while the window is being
/// moved, if drawing gets in the way of that.
const MOVING_INTERVAL: Duration = Duration::from_millis(33);
const MARGIN: Margin = Margin {
    left: 20,
    right: 20,
    top: 16,
    bottom: 8,
};

pub struct App {
    controller: Controller,
    output: AudioOutput,
    files: Files,
    exporter: Exporter,
    loader: SampleLoader,
    kits: KitLoader,
    title: String,
    /// The track whose knobs are shown.
    selected: usize,
    /// Where each track was drawn last.
    rows: [Rect; TRACKS],
    /// The track that a file being dragged over the window would go to.
    drop_target: Option<usize>,
    pressed: Option<PressedStep>,
    /// What dragging a step up or down sets.
    drag_sets: StepValue,
    /// The number field that was being typed into in the last frame.
    typing: Option<Id>,
    /// Whether an undo step is being made.
    editing: bool,
    /// Whether the user wants to quit, but might lose something by it.
    asked_to_quit: bool,
    notice: Option<Notice>,
}

impl App {
    /// Copies of unsaved work are kept in `recovery_folder`.
    pub fn new(ctx: &egui::Context, recovery_folder: &Path) -> Self {
        look::apply(ctx);
        platform::fit_to_screen(ctx, WINDOW_SIZE);
        let repaint = ctx.clone();
        let (output, mut controller) = AudioOutput::start(move || repaint.request_repaint());
        controller.load_demo();
        let repaint = ctx.clone();
        let autosave = Autosave::start(recovery_folder, AUTOSAVE_INTERVAL, move || {
            repaint.request_repaint();
        });
        quit::watch(ctx);
        Self {
            controller,
            output,
            files: Files::new(autosave),
            exporter: Exporter::default(),
            loader: SampleLoader::default(),
            kits: KitLoader::default(),
            title: String::new(),
            selected: 0,
            rows: [Rect::NOTHING; TRACKS],
            drop_target: None,
            pressed: None,
            drag_sets: StepValue::Velocity,
            typing: None,
            editing: false,
            asked_to_quit: false,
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
        if let Some(field) = typing
            && self.typing != typing
            && let Some(mut state) = TextEditState::load(ui.ctx(), field)
        {
            // Cmd+Z doesn't bring back what was typed there another time.
            state.clear_undoer();
            state.store(ui.ctx(), field);
        }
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
            press.end();
        }
    }

    /// Loads a file dropped on a track, and shows which track that would be while
    /// one is being dragged. Beside the tracks, it goes to the selected one.
    fn take_drops(&mut self, ui: &Ui) {
        let (dragging, dropped) = ui.input(|input| {
            let dropped = input.raw.dropped_files.iter();
            let paths: Vec<PathBuf> = dropped.map(|file| file.path().to_owned()).collect();
            (!input.raw.hovered_files.is_empty(), paths)
        });
        self.drop_target = None;
        if (!dragging && dropped.is_empty()) || self.is_asking() {
            return;
        }
        let pointer = platform::pointer(ui.ctx());
        let under = |row: &Rect| pointer.is_some_and(|at| row.y_range().contains(at.y));
        let track = self.rows.iter().position(under).unwrap_or(self.selected);
        if let Some(path) = dropped.first() {
            self.selected = track;
            samples::load(&mut self.controller, &mut self.files, track, path);
            if dropped.len() > 1 {
                self.notify(ui, "Only the first file was loaded".into());
            }
        } else {
            self.drop_target = Some(track);
            // Nothing else tells that the pointer has moved.
            ui.ctx().request_repaint();
        }
    }

    /// Whether a question or a dialog is in front and the keys belong to it.
    fn is_asking(&self) -> bool {
        self.files.is_asking() || self.exporter.is_asking() || self.loader.is_asking()
    }

    /// Loads a kit that has been downloaded, or waits for a better moment.
    fn follow_kits(&mut self, ui: &Ui) {
        self.kits.follow_project(&self.controller);
        if !self.kits.is_loading() {
            return;
        }
        if self.editing || self.is_asking() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        } else if let Some(news) = self.kits.take_news(&mut self.controller, &mut self.files) {
            self.notify(ui, news);
        }
    }

    fn follow_playback(&mut self) {
        self.controller.update(self.output.heard_frame());
        self.controller.take_hits();
    }

    /// Has unsaved changes copied, tells the system about them and shows them in the
    /// window's title.
    fn follow_changes(&mut self, ctx: &egui::Context) {
        self.files.autosave(&self.controller);
        quit::set_unsaved_changes(self.may_lose_work(ctx));
        let title = self.files.window_title(&self.controller);
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// Whether quitting could lose unsaved changes, or a number that is still
    /// being typed.
    fn may_lose_work(&self, ctx: &egui::Context) -> bool {
        self.controller.has_unsaved_changes() || ctx.text_edit_focused()
    }

    fn toggle_play(&mut self) {
        self.controller.apply(if self.controller.state().playing {
            Action::Stop
        } else {
            Action::Play
        });
    }

    /// Everything in the window. Returns what was chosen in the menu.
    fn panel(&mut self, ui: &mut Ui) -> Option<MenuChoice> {
        /// Between the parts of the window.
        const SPACE: f32 = 10.0;
        const BELOW_GRID: f32 =
            TRACK_PANEL_HEIGHT + EFFECTS_HEIGHT + FOOTER_HEIGHT + 2.0 * SPACE + GAP;
        ui.spacing_mut().item_spacing.y = 0.0;
        let from_menu = self.transport(ui);
        ui.add_space(SPACE);
        self.patterns(ui);
        ui.add_space(SPACE);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.set_min_height(24.0);
            self.step_values(ui);
            ui.add_space(SPACE);
            ui.spacing_mut().item_spacing.x = 16.0;
            self.show_status(ui);
        });
        ui.add_space(GAP);
        // The steps take what the rest leaves.
        let height = ui.available_height() - BELOW_GRID;
        ui.scope(|ui| self.grid(ui, height));
        ui.add_space(SPACE);
        self.track_knobs(ui);
        ui.add_space(GAP);
        self.effects(ui);
        ui.add_space(SPACE);
        self.footer(ui);
        from_menu
    }
}

impl eframe::App for App {
    /// Runs before every [`Self::ui`], and also while the window can't be seen.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.files.follow_dialog(&mut Surroundings {
            controller: &mut self.controller,
            ctx,
            frame,
        });
        self.exporter
            .follow_dialog(&self.controller, &self.files, ctx);
        self.loader.follow_dialog(
            &mut self.files,
            &mut Surroundings {
                controller: &mut self.controller,
                ctx,
                frame,
            },
        );
        let kept_open = self.files.keep_open(self.may_lose_work(ctx), ctx);
        if kept_open || quit::was_refused() {
            // Left to `ui`, where a number being typed can be taken into use.
            self.asked_to_quit = true;
            ctx.request_repaint();
        }
        self.follow_changes(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.follow_playback();
        self.follow_kits(ui);
        self.begin_edit(ui);
        self.take_drops(ui);
        // Undos, redos and requests are taken out before the widgets are drawn,
        // but applied after they have handled what came before.
        let mut undos = undo_keys_pressed(ui);
        let mut request = std::mem::take(&mut self.asked_to_quit).then_some(Request::Quit);
        let was_asking = self.files.is_asking();
        if self.is_asking() {
            undos.clear();
        } else {
            self.take_keys(ui);
            request = request.or(request_made(ui));
        }
        if request.is_some() {
            // A number being typed belongs to the project as it is now.
            ui.memory_mut(|memory| memory.stop_text_input());
        }
        let from_menu = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL).inner_margin(MARGIN))
            .show(ui, |ui| self.panel(ui))
            .inner;
        match from_menu {
            Some(MenuChoice::Request(chosen)) => request = Some(chosen),
            Some(MenuChoice::Edit(action)) => undos.push(action),
            None => {}
        }
        let lost_focus = |input: &egui::InputState| {
            let mut events = input.events.iter();
            events.any(|event| *event == egui::Event::WindowFocused(false))
        };
        if !undos.is_empty() || request.is_some() || ui.input(lost_focus) {
            // Or the next movement would bring the undone change back, or change
            // a project that has just been opened. And if the window loses
            // focus, the release may never be reported.
            self.let_go(ui);
            ui.ctx().request_repaint();
        }
        for action in undos {
            self.undo_or_redo(ui, action);
        }
        if let Some(request) = request {
            let mut around = Surroundings {
                controller: &mut self.controller,
                ctx: ui.ctx(),
                frame,
            };
            self.files.request(request, &mut around);
        }
        self.loader.open_dialog(frame);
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
            self.exporter
                .show_choices(&self.controller, ui.ctx(), frame);
        }
        self.files.show_message(&mut Surroundings {
            controller: &mut self.controller,
            ctx: ui.ctx(),
            frame,
        });
        self.end_edit(ui);
        self.follow_changes(ui.ctx());
        if self.controller.state().playing {
            if platform::is_window_moving() {
                ui.ctx().request_repaint_after(MOVING_INTERVAL);
            } else {
                ui.ctx().request_repaint();
            }
        }
    }

    /// Runs on every normal quit, but not after a crash.
    fn on_exit(&mut self) {
        self.files.finish();
        self.exporter.finish();
    }
}
