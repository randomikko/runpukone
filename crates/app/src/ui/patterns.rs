//! The row of 16 patterns.

use eframe::egui::{
    self, Align2, FontId, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, vec2,
};
use runpukone_core::{Action, PATTERNS};

use super::App;
use super::keys::pressed_or_clicked;
use super::look::{
    ACCENT, CORNERS, Choice, GAP, LIGHT, Lit, PANEL, TEXT_DIM, choose, draw_focus, strong, triangle,
};

impl App {
    /// The 16 patterns: the one that is shown is light, the playing one has a
    /// triangle, and the queued one is outlined.
    pub(super) fn patterns(&mut self, ui: &mut Ui) {
        const SIZE: Vec2 = vec2(33.0, 30.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.set_min_height(SIZE.y);
            ui.colored_label(TEXT_DIM, "Pattern");
            ui.add_space(3.0);
            for pattern in 0..PATTERNS {
                let (_, response) = ui.allocate_exact_size(SIZE, Sense::click());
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
                draw_pattern(ui, &response, pattern, &look);
            }
            ui.add_space(12.0);
            self.pattern_clicks(ui);
        });
    }

    /// Chooses what clicking a pattern does.
    fn pattern_clicks(&mut self, ui: &mut Ui) {
        ui.colored_label(TEXT_DIM, "Click to");
        let state = self.controller.state();
        let (shown, following) = (state.pattern, state.following);
        let choices = [
            Choice {
                name: "Play",
                label: "Clicking a pattern plays it",
                help: "Click a pattern to play it from the next bar on. \
                       The grid shows what is playing.",
                chosen: following,
            },
            Choice {
                name: "Edit",
                label: "Clicking a pattern edits it",
                help: "Click a pattern to edit it while another one plays.",
                chosen: !following,
            },
        ];
        let [play, edit] = choose(ui, 48.0, choices);
        for (response, chosen, action) in [
            (play, following, Action::FollowPlayback),
            (edit, !following, Action::ShowPattern(shown)),
        ] {
            if pressed_or_clicked(ui, &response) && !chosen {
                self.controller.apply(action);
                self.notice = None;
            }
        }
    }
}

struct PatternLook {
    shown: bool,
    playing: bool,
    queued: bool,
}

fn draw_pattern(ui: &Ui, response: &Response, pattern: usize, look: &PatternLook) {
    const OUTLINE: f32 = 2.0;
    let rect = response.rect;
    let (fill, text) = Lit::light(look.shown).colors(response);
    let painter = ui.painter();
    if look.queued {
        let stroke = Stroke::new(OUTLINE, ACCENT);
        painter.rect_stroke(rect, CORNERS, stroke, StrokeKind::Inside);
        // Set in from the outline, so that it can be seen around a light one.
        painter.rect_filled(rect.shrink(OUTLINE + 2.0), CORNERS - 2.0, fill);
    } else {
        painter.rect_filled(rect, CORNERS, fill);
    }
    let mut center = rect.center();
    if look.playing {
        // Beside the number, which makes room for it.
        center.x += GAP - 0.5;
        let color = if look.shown { PANEL } else { ACCENT };
        painter.add(egui::Shape::convex_polygon(
            triangle(rect.left_center() + vec2(8.5, 0.0), 9.0),
            color,
            Stroke::NONE,
        ));
    }
    let font = match look.shown || look.playing || look.queued {
        true => strong(13.0),
        false => FontId::proportional(13.0),
    };
    let text = if look.queued && !look.shown {
        LIGHT
    } else {
        text
    };
    painter.text(center, Align2::CENTER_CENTER, pattern + 1, font, text);
    draw_focus(ui, response, rect);
}
