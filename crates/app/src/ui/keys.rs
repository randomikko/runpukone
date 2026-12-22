//! What the keys do.

use eframe::egui::{self, Key, Response, Ui};
use runpukone_core::{Action, TRACK_NAMES, TRACKS};

use super::App;
use crate::files::Request;

/// Each track's name and the key that plays its voice.
pub(super) const VOICES: [(&str, Key); TRACKS] = [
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
pub(super) const SELECT_KEYS: [Key; TRACKS] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
];

impl App {
    /// Plays voices and selects tracks.
    pub(super) fn take_keys(&mut self, ui: &Ui) {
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
}

/// Whether a button has been pressed with the mouse, or clicked by other means.
/// For what depends on the pattern being heard, which might change between the
/// press and the release.
pub(super) fn pressed_or_clicked(ui: &Ui, response: &Response) -> bool {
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
pub(super) fn request_made(ui: &Ui) -> Option<Request> {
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
pub(super) fn undo_keys_pressed(ui: &Ui) -> Vec<Action> {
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

/// The keys that have just gone down, and whether Shift was held. Holding a key
/// counts once, and shortcuts such as Cmd+S don't count.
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
