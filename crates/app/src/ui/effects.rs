//! The row of knobs for the shared reverb and delay.

use eframe::egui::{self, Align2, FontId, Sense, Ui, vec2};
use runpukone_core::{Action, Delay, EFFECT_RANGE, FEEDBACK_RANGE, NoteLength, Reverb, Sends};

use super::{App, Dial, GAP, KNOB_SIZE, TEXT_DIM, VOICES, turn_dial};

impl App {
    /// How much of the selected track goes to each effect, and then the effects
    /// themselves.
    pub(super) fn effects(&mut self, ui: &mut Ui) {
        const GROUP_GAP: f32 = 24.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            self.sends(ui);
            ui.add_space(GROUP_GAP);
            self.reverb(ui);
            ui.add_space(GROUP_GAP);
            self.delay(ui);
        });
    }

    fn sends(&mut self, ui: &mut Ui) {
        let track = self.selected;
        let name = VOICES[track].0;
        let (rect, _) = ui.allocate_exact_size(vec2(108.0, KNOB_SIZE.y), Sense::hover());
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            format!("{name} sends"),
            FontId::proportional(13.0),
            TEXT_DIM,
        );
        let before = self.controller.state().project.effects.sends[track];
        let mut sends = before;
        let default = Sends::default();
        // Its own id for each track, like the knobs of the voices.
        ui.push_id(("sends", track), |ui| {
            for (name, value, default) in [
                ("Reverb", &mut sends.reverb, default.reverb),
                ("Delay", &mut sends.delay, default.delay),
            ] {
                let label = format!("{} {name} send", VOICES[track].0);
                turn(ui, name, &label, value, default);
            }
        });
        if sends != before {
            self.controller.apply(Action::SetSends { track, sends });
        }
    }

    fn reverb(&mut self, ui: &mut Ui) {
        let before = self.controller.state().project.effects.reverb;
        let mut reverb = before;
        let default = Reverb::default();
        for (name, value, default) in [
            ("Reverb decay", &mut reverb.decay, default.decay),
            ("Reverb tone", &mut reverb.tone, default.tone),
        ] {
            turn(ui, name, name, value, default);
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
            name: "Delay feedback",
            label: "Delay feedback",
            range: FEEDBACK_RANGE,
            default: default.feedback,
            show: &|value| format!("{}%", value.round()),
        };
        if let Some(value) = turn_dial(ui, &feedback, delay.feedback) {
            delay.feedback = value;
        }
        turn(
            ui,
            "Delay tone",
            "Delay tone",
            &mut delay.tone,
            default.tone,
        );
        if delay != before {
            self.controller.apply(Action::SetDelay(delay));
        }
    }
}

/// A knob from 0 to 100.
fn turn(ui: &mut Ui, name: &str, label: &str, value: &mut f64, default: f64) {
    let dial = Dial {
        name,
        label,
        range: EFFECT_RANGE,
        default,
        show: &|value| value.round().to_string(),
    };
    if let Some(turned) = turn_dial(ui, &dial, *value) {
        *value = turned;
    }
}

/// A list of note lengths, in the space of a knob.
fn choose_time(ui: &mut Ui, time: &mut NoteLength) {
    let (rect, _) = ui.allocate_exact_size(KNOB_SIZE, Sense::hover());
    ui.painter().text(
        rect.center_top(),
        Align2::CENTER_TOP,
        "Delay time",
        FontId::proportional(13.0),
        TEXT_DIM,
    );
    let list = egui::Rect::from_center_size(rect.center(), vec2(KNOB_SIZE.x, 24.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        let response = egui::ComboBox::from_id_salt("delay time")
            .width(KNOB_SIZE.x)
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
