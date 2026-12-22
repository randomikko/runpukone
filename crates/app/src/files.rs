//! Saves, opens and starts projects, warns before unsaved changes are lost, and
//! offers them back after a crash.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::task::{self, Poll, Wake, Waker};

use eframe::egui::{self, Key, Modifiers, RichText, ViewportCommand, vec2};
use runpukone_core::{Autosave, Controller};

use crate::dialogs::{self, Choice};
use crate::ui::{ACCENT, PANEL, PLAYHEAD};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    New,
    Open,
    /// Asks for a file if the project doesn't have one yet.
    Save,
    SaveAs,
    Quit,
}

pub struct Files {
    /// The project's file, once it has one.
    path: Option<PathBuf>,
    /// What to call the project until then.
    placeholder: &'static str,
    /// An open file dialog, and what its answer is for.
    dialog: Option<(Choice, Purpose)>,
    message: Option<Message>,
    /// Whether the window may close even if there are unsaved changes.
    quitting: bool,
    autosave: Autosave,
}

enum Purpose {
    Open,
    /// `then` is what the user was about to do when asked to save.
    Save {
        then: Option<Request>,
    },
}

/// Shown on top of the interface until it is answered.
enum Message {
    /// Unsaved changes would be lost by the request.
    Unsaved(Request),
    /// A crash has left work that can be restored.
    Leftover,
    Problem {
        title: String,
        details: String,
    },
}

#[derive(Clone, Copy)]
enum Answer {
    Save,
    DontSave,
    Restore,
    Discard,
    Dismiss,
}

impl Files {
    /// For the demo beat, which has no file.
    pub fn new(autosave: Autosave) -> Self {
        let mut files = Self {
            path: None,
            placeholder: "Demo beat",
            dialog: None,
            message: None,
            quitting: false,
            autosave,
        };
        files.ask_about_crash();
        files
    }

    /// Keeps the copy of unsaved work up to date.
    pub fn autosave(&mut self, controller: &Controller) {
        self.autosave.follow(controller, self.path.as_deref());
    }

    /// Why unsaved work wouldn't survive a crash at the moment, if it wouldn't.
    pub fn autosave_problem(&self) -> Option<String> {
        let problem = self.autosave.problem()?;
        Some(format!("Autosave isn't working: {problem}"))
    }

    /// To be called when the app is quitting normally.
    pub fn finish(&mut self) {
        self.autosave.finish();
    }

    /// Offers work left by a crash, or says that it can't be offered.
    fn ask_about_crash(&mut self) {
        if self.autosave.leftover().is_some() {
            self.message = Some(Message::Leftover);
        } else if let Some(details) = self.autosave.take_lost() {
            self.message = Some(Message::Problem {
                title: "Some unsaved work can't be restored".into(),
                details,
            });
        }
    }

    /// Whether a dialog or message is in front and the keys belong to it.
    pub fn is_asking(&self) -> bool {
        self.dialog.is_some() || self.message.is_some()
    }

    pub fn window_title(&self, controller: &Controller) -> String {
        let edited = if controller.has_unsaved_changes() {
            " (edited)"
        } else {
            ""
        };
        format!("{}{edited} - Runpukone", self.name())
    }

    fn name(&self) -> String {
        match &self.path {
            Some(path) => name_of(path),
            None => self.placeholder.into(),
        }
    }

    /// Does what was asked, or first asks what to do with unsaved changes.
    pub fn request(
        &mut self,
        request: Request,
        controller: &mut Controller,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        if self.dialog.is_some() {
            return;
        }
        match request {
            Request::Save => self.save(None, controller, ctx, frame),
            Request::SaveAs => self.ask_where_to_save(None, frame),
            Request::New | Request::Open | Request::Quit => {
                if controller.has_unsaved_changes() {
                    self.message = Some(Message::Unsaved(request));
                    // So that the keys answer the question.
                    ctx.memory_mut(|memory| memory.stop_text_input());
                    ctx.request_repaint();
                } else {
                    self.carry_out(request, controller, ctx, frame);
                }
            }
        }
    }

    /// Keeps the window open if closing it would lose unsaved changes.
    pub fn handle_closing(
        &mut self,
        controller: &mut Controller,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        let closing = ctx.input(|input| input.viewport().close_requested());
        if closing && !self.quitting && controller.has_unsaved_changes() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.request(Request::Quit, controller, ctx, frame);
        }
    }

    /// Does what an open file dialog was for, once a file has been chosen.
    pub fn follow_dialog(
        &mut self,
        controller: &mut Controller,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        let Some((choice, _)) = &mut self.dialog else {
            return;
        };
        let waker = Waker::from(Arc::new(Repaint(ctx.clone())));
        let mut task = task::Context::from_waker(&waker);
        let Poll::Ready(path) = choice.as_mut().poll(&mut task) else {
            return;
        };
        let purpose = self.dialog.take().map(|(_, purpose)| purpose);
        // If the dialog was cancelled, so is everything that waited for it.
        let (Some(path), Some(purpose)) = (path, purpose) else {
            return;
        };
        match purpose {
            Purpose::Open => match controller.open(&path) {
                Ok(()) => self.path = Some(path),
                Err(error) => {
                    self.message = Some(Message::Problem {
                        title: format!("“{}” can't be opened", name_of(&path)),
                        details: error.to_string(),
                    });
                }
            },
            Purpose::Save { then } => self.save_as(path, then, controller, ctx, frame),
        }
    }

    /// Goes ahead with New, Open or Quit, whatever that does to the changes.
    fn carry_out(
        &mut self,
        request: Request,
        controller: &mut Controller,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        match request {
            Request::New => {
                controller.new_project();
                self.path = None;
                self.placeholder = "Untitled";
            }
            Request::Open => self.dialog = Some((dialogs::file_to_open(frame), Purpose::Open)),
            Request::Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Request::Save | Request::SaveAs => unreachable!("saving loses nothing"),
        }
    }

    fn save(
        &mut self,
        then: Option<Request>,
        controller: &mut Controller,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        match self.path.clone() {
            Some(path) => self.save_as(path, then, controller, ctx, frame),
            None => self.ask_where_to_save(then, frame),
        }
    }

    fn ask_where_to_save(&mut self, then: Option<Request>, frame: &eframe::Frame) {
        let choice = dialogs::file_to_save(frame, &self.name());
        self.dialog = Some((choice, Purpose::Save { then }));
    }

    fn save_as(
        &mut self,
        path: PathBuf,
        then: Option<Request>,
        controller: &mut Controller,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        match controller.save(&path) {
            Ok(()) => {
                self.path = Some(path);
                if let Some(request) = then {
                    self.carry_out(request, controller, ctx, frame);
                }
            }
            Err(error) => {
                self.message = Some(Message::Problem {
                    title: format!("“{}” can't be saved", name_of(&path)),
                    details: format!(
                        "{error}.\nPress Shift+Cmd+S to save the project somewhere else."
                    ),
                });
            }
        }
    }

    /// Shows the message, if there is one, and acts on the answer.
    pub fn show_message(
        &mut self,
        controller: &mut Controller,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        let (title, details, buttons): (_, _, &[_]) = match &self.message {
            None => return,
            Some(Message::Leftover) => {
                let Some(leftover) = self.autosave.leftover() else {
                    return;
                };
                let (title, details) = match &leftover.work.path {
                    None => (
                        "Restore the beat you hadn't saved?".into(),
                        "Runpukone didn't quit normally while you were working on it.",
                    ),
                    Some(path) => (
                        format!("Restore the unsaved changes to “{}”?", name_of(path)),
                        if leftover.outdated {
                            "Runpukone didn't quit normally. The file has been saved again \
                             since then, and saving the restored beat would replace that."
                        } else {
                            "Runpukone didn't quit normally. The file itself stays as it is \
                             until you save."
                        },
                    ),
                };
                let buttons = &[
                    ("Restore", Answer::Restore),
                    ("Discard", Answer::Discard),
                    ("Later", Answer::Dismiss),
                ];
                (title, details, buttons)
            }
            Some(Message::Unsaved(_)) => (
                format!("Save the changes to “{}”?", self.name()),
                "They will be lost if you don't save them.",
                &[
                    ("Save", Answer::Save),
                    ("Don't save", Answer::DontSave),
                    ("Cancel", Answer::Dismiss),
                ],
            ),
            Some(Message::Problem { title, details }) => {
                (title.clone(), details.as_str(), &[("OK", Answer::Dismiss)])
            }
        };
        let mut answer = None;
        // Return is for the first button, unless Tab has moved to another.
        if ctx.memory(|memory| memory.focused().is_none())
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
        {
            answer = Some(buttons[0].1);
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            answer = Some(Answer::Dismiss);
        }
        egui::Modal::new(egui::Id::unique("message"))
            .frame(egui::Frame::popup(&ctx.global_style()).inner_margin(20.0))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new(title).size(16.0).color(PLAYHEAD));
                ui.add_space(8.0);
                ui.label(details);
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    for (i, &(label, meaning)) in buttons.iter().enumerate() {
                        let button = if i == 0 {
                            egui::Button::new(RichText::new(label).color(PANEL)).fill(ACCENT)
                        } else {
                            egui::Button::new(label)
                        };
                        if ui.add(button.min_size(vec2(88.0, 28.0))).clicked() {
                            answer = Some(meaning);
                        }
                    }
                });
            });
        let Some(answer) = answer else { return };
        match (self.message.take(), answer) {
            (Some(Message::Unsaved(request)), Answer::Save) => {
                self.save(Some(request), controller, ctx, frame);
            }
            (Some(Message::Unsaved(request)), Answer::DontSave) => {
                self.carry_out(request, controller, ctx, frame);
            }
            (Some(Message::Leftover), answer) => {
                match answer {
                    Answer::Restore => {
                        self.path = self.autosave.restore(controller);
                        self.placeholder = "Recovered beat";
                    }
                    Answer::Discard => self.autosave.discard(),
                    _ => self.autosave.postpone(),
                }
                self.ask_about_crash();
            }
            _ => {}
        }
        ctx.request_repaint();
    }
}

fn name_of(path: &Path) -> String {
    let name = path.file_stem().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Draws the interface again when a file dialog has been answered.
struct Repaint(egui::Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }
}
