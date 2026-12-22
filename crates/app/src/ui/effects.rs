//! How much of a track goes to the reverb and the delay, and the effects that
//! the whole beat shares.

use eframe::egui::{self, Align2, FontId, Sense, Ui, vec2};
use runpukone_core::{
    Action, DRIVE_RANGE, Delay, EFFECT_RANGE, FEEDBACK_RANGE, NoteLength, Reverb, Sends,
};

use super::App;
use super::keys::VOICES;
use super::knobs::{
    Dial, DialSize, PADDING, SEPARATOR_WIDTH, SMALL_KNOB_SIZE, panel, separator, turn_dial,
};
use super::look::{GAP, LIGHT, TEXT_DIM, strong};

/// The height of [`App::effects`].
pub(super) const EFFECTS_HEIGHT: f32 = SMALL_KNOB_SIZE.y + 2.0 * PADDING.y;

impl App {
    /// The effects that all tracks share.
    pub(super) fn effects(&mut self, ui: &mut Ui) {
        panel(ui, EFFECTS_HEIGHT, |ui| {
            // Six knobs, three titles and two lines fill the row.
            title(ui, "Reverb", 54.0);
            self.reverb(ui);
            separator(ui, SMALL_KNOB_SIZE.y);
            title(ui, "Delay", 44.0);
            self.delay(ui);
            let drive = 50.0 + SMALL_KNOB_SIZE.x + SEPARATOR_WIDTH + 2.0 * GAP;
            ui.add_space((ui.available_width() - drive).max(0.0));
            separator(ui, SMALL_KNOB_SIZE.y);
            title(ui, "Master", 50.0);
            self.drive(ui);
        });
    }

    /// How much of the selected track goes to each effect.
    pub(super) fn sends(&mut self, ui: &mut Ui) {
        let track = self.selected;
        let before = self.controller.state().project.effects.sends[track];
        let mut sends = before;
        let default = Sends::default();
        for (name, value, default) in [
            ("Reverb", &mut sends.reverb, default.reverb),
            ("Delay", &mut sends.delay, default.delay),
        ] {
            let label = format!("{} {name} send", VOICES[track].0);
            let name = format!("{name} send");
            turn(ui, &name, &label, value, default, DialSize::Large);
        }
        if sends != before {
            self.controller.apply(Action::SetSends { track, sends });
        }
    }

    fn reverb(&mut self, ui: &mut Ui) {
        let before = self.controller.state().project.effects.reverb;
        let mut reverb = before;
        let default = Reverb::default();
        for (name, label, value, default) in [
            ("Decay", "Reverb decay", &mut reverb.decay, default.decay),
            ("Tone", "Reverb tone", &mut reverb.tone, default.tone),
        ] {
            turn(ui, name, label, value, default, DialSize::Small);
        }
        if reverb != before {
            self.controller.apply(Action::SetReverb(reverb));
        }
    }

    fn delay(&mut self, ui: &mut Ui) {
        let before = self.controller.state().project.effects.delay;
        let mut delay = before;
        let default = Delay::default();
        choose_time(ui, &mut delay.time);
        let feedback = Dial {
            name: "Feedback",
            label: "Delay feedback",
            range: FEEDBACK_RANGE,
            default: default.feedback,
            show: &|value| format!("{}%", value.round()),
            size: DialSize::Small,
        };
        if let Some(value) = turn_dial(ui, &feedback, delay.feedback) {
            delay.feedback = value;
        }
        turn(
            ui,
            "Tone",
            "Delay tone",
            &mut delay.tone,
            default.tone,
            DialSize::Small,
        );
        if delay != before {
            self.controller.apply(Action::SetDelay(delay));
        }
    }

    fn drive(&mut self, ui: &mut Ui) {
        let dial = Dial {
            name: "Drive",
            label: "Master drive",
            range: DRIVE_RANGE,
            default: 0.0,
            show: &|value| value.round().to_string(),
            size: DialSize::Small,
        };
        let drive = self.controller.state().project.effects.drive;
        if let Some(drive) = turn_dial(ui, &dial, drive) {
            self.controller.apply(Action::SetDrive(drive));
        }
    }
}

/// Names a group of knobs.
fn title(ui: &mut Ui, name: &str, width: f32) {
    let size = vec2(width, SMALL_KNOB_SIZE.y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        name,
        strong(13.0),
        LIGHT,
    );
}

/// A knob from 0 to 100.
fn turn(ui: &mut Ui, name: &str, label: &str, value: &mut f64, default: f64, size: DialSize) {
    let dial = Dial {
        name,
        label,
        range: EFFECT_RANGE,
        default,
        show: &|value| value.round().to_string(),
        size,
    };
    if let Some(turned) = turn_dial(ui, &dial, *value) {
        *value = turned;
    }
}

/// A list of note lengths, in the space of a small knob.
fn choose_time(ui: &mut Ui, time: &mut NoteLength) {
    let (rect, _) = ui.allocate_exact_size(SMALL_KNOB_SIZE, Sense::hover());
    ui.painter().text(
        rect.left_top() + vec2(1.0, 0.0),
        Align2::LEFT_TOP,
        "Time",
        FontId::proportional(12.0),
        TEXT_DIM,
    );
    let list = rect.with_min_y(rect.bottom() - 22.0);
    let list = list.with_max_x(rect.right() - 6.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        ui.spacing_mut().interact_size.y = list.height();
        let response = egui::ComboBox::from_id_salt("delay time")
            .width(list.width())
            .height(f32::INFINITY)
            .selected_text(note_name(*time))
            .show_ui(ui, |ui| {
                for length in NoteLength::ALL {
                    ui.selectable_value(time, length, note_name(length));
                }
            })
            .response;
        response.widget_info(|| {
            let label = format!("Delay time {}", note_name(*time));
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, label)
        });
    });
}

fn note_name(length: NoteLength) -> &'static str {
    match length {
        NoteLength::Sixteenth => "1/16",
        NoteLength::EighthTriplet => "1/8 triplet",
        NoteLength::Eighth => "1/8",
        NoteLength::QuarterTriplet => "1/4 triplet",
        NoteLength::DottedEighth => "1/8 dotted",
        NoteLength::Quarter => "1/4",
        NoteLength::DottedQuarter => "1/4 dotted",
        NoteLength::Half => "1/2",
    }
}
