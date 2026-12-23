//! The colours and fonts of the interface, and the shapes that its parts share.
//!
//! The accent colour belongs to sound: hits, how far a knob is turned, what is
//! playing or queued, and recording. Problems and the main button of a message
//! have it too. Whatever is chosen or shown is light instead, so that the two
//! can't be mistaken for each other.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak,
    Rect, Response, Role, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetInfo,
    epaint::text::VariationCoords, vec2,
};

pub const PANEL: Color32 = Color32::from_rgb(0x13, 0x14, 0x17);
/// What groups of knobs, menus and messages lie on.
pub const SURFACE: Color32 = Color32::from_rgb(0x1e, 0x20, 0x24);
/// Buttons and number fields.
pub const CONTROL: Color32 = Color32::from_rgb(0x2d, 0x30, 0x36);
const CONTROL_HOVERED: Color32 = Color32::from_rgb(0x3b, 0x3f, 0x47);
/// The part of a scale, around a knob or on a slider, that isn't filled.
pub const SCALE: Color32 = Color32::from_rgb(0x4a, 0x4e, 0x58);
pub const TEXT: Color32 = Color32::from_rgb(0xd6, 0xd6, 0xd3);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0xa0, 0xa3, 0xa9);
/// Whatever is chosen or shown, playheads and headings.
pub const LIGHT: Color32 = Color32::from_rgb(0xf2, 0xf0, 0xea);
pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0x6a, 0x2b);
/// What is left of a value that the accent colour doesn't fill.
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x6e, 0x36, 0x1e);

pub const CORNERS: f32 = 4.0;
/// The space between things that belong together.
pub const GAP: f32 = 6.0;

/// The Mac's own font, which is drawn heavier than egui's and so reads better
/// when it is small.
const FONT_FILE: &str = "/System/Library/Fonts/SFNS.ttf";

/// Sets up the fonts and the look of egui's own widgets.
pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        for (text_style, size) in [
            (TextStyle::Body, 13.0),
            (TextStyle::Button, 13.0),
            (TextStyle::Small, 11.0),
        ] {
            style
                .text_styles
                .insert(text_style, FontId::proportional(size));
        }
        let visuals = &mut style.visuals;
        visuals.panel_fill = PANEL;
        visuals.window_fill = SURFACE;
        visuals.window_stroke = Stroke::new(1.0, CONTROL_HOVERED);
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = ACCENT;
        // The part of a slider's rail up to its handle.
        visuals.slider_trailing_fill = true;
        visuals.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.45 };
        for (widget, fill) in [
            (&mut visuals.widgets.inactive, CONTROL),
            (&mut visuals.widgets.hovered, CONTROL_HOVERED),
            (&mut visuals.widgets.active, CONTROL_HOVERED),
            (&mut visuals.widgets.open, CONTROL_HOVERED),
        ] {
            // Of buttons and number fields.
            widget.weak_bg_fill = fill;
            // Of the rail of a slider, and of radio buttons.
            widget.bg_fill = SCALE;
            widget.bg_stroke = Stroke::NONE;
            widget.corner_radius = CornerRadius::same(CORNERS as u8);
            widget.expansion = 0.0;
        }
    });
}

/// egui's own fonts, with the Mac's in front of them if it is where it should
/// be.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let mut strong = fonts.families[&FontFamily::Proportional].clone();
    if let Ok(font) = std::fs::read(FONT_FILE) {
        // It is needed for as long as the app runs, in two weights.
        let font: &'static [u8] = font.leak();
        let regular = fonts.families.entry(FontFamily::Proportional).or_default();
        for (name, weight, family) in [("Mac", 450.0, regular), ("Mac strong", 650.0, &mut strong)]
        {
            let tweak = FontTweak {
                // The optical size is the one for small text.
                coords: VariationCoords::new([(b"wght", weight), (b"opsz", 17.0)]),
                ..FontTweak::default()
            };
            let data = FontData::from_static(font).tweak(tweak);
            fonts.font_data.insert(name.into(), Arc::new(data));
            family.insert(0, name.into());
        }
    }
    fonts.families.insert(strong_family(), strong);
    fonts
}

fn strong_family() -> FontFamily {
    FontFamily::Name("strong".into())
}

/// The font for headings and for small text that has to stand out.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, strong_family())
}

/// Whether a drawn button is chosen, and what that means.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lit {
    Off,
    /// Chosen among others, or simply on.
    Light,
    /// On, and to do with sound.
    Accent,
}

impl Lit {
    pub fn light(on: bool) -> Self {
        if on { Self::Light } else { Self::Off }
    }

    pub fn accent(on: bool) -> Self {
        if on { Self::Accent } else { Self::Off }
    }

    /// The colours of a button and of what is written on it.
    pub fn colors(self, response: &Response) -> (Color32, Color32) {
        match self {
            Self::Off if response.hovered() => (CONTROL_HOVERED, LIGHT),
            Self::Off => (CONTROL, TEXT),
            Self::Light => (LIGHT, PANEL),
            Self::Accent => (ACCENT, PANEL),
        }
    }
}

/// Draws a button with a text on it.
pub fn draw_button(ui: &Ui, response: &Response, text: &str, lit: Lit) {
    let rect = response.rect;
    let (fill, color) = lit.colors(response);
    ui.painter().rect_filled(rect, CORNERS, fill);
    let font = match lit {
        Lit::Off => FontId::proportional(12.5),
        _ => strong(12.5),
    };
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    draw_focus(ui, response, rect);
}

/// The triangle at the right end of a button that opens a menu.
pub fn draw_menu_mark(ui: &Ui, button: &Response) {
    let center = button.rect.right_center() - vec2(15.0, 0.0);
    let corners = [vec2(-4.0, -2.0), vec2(4.0, -2.0), vec2(0.0, 3.0)];
    ui.painter().add(egui::Shape::convex_polygon(
        corners.map(|corner| center + corner).to_vec(),
        TEXT,
        Stroke::NONE,
    ));
}

/// Writes on one line, cut short if it is wider than `width`. `left` is the
/// middle of its left edge.
pub fn draw_truncated(
    ui: &Ui,
    left: egui::Pos2,
    width: f32,
    text: &str,
    size: f32,
    color: Color32,
) {
    let font = FontId::proportional(size);
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = ui.painter().layout_job(job);
    let corner = left - vec2(0.0, galley.size().y / 2.0);
    ui.painter().galley(corner, galley, color);
}

/// Shows which control the keyboard has been moved to with Tab.
pub fn draw_focus(ui: &Ui, response: &Response, rect: Rect) {
    if response.has_focus() {
        let stroke = Stroke::new(1.5, LIGHT);
        ui.painter()
            .rect_stroke(rect.expand(2.0), CORNERS + 2.0, stroke, StrokeKind::Outside);
    }
}

/// Buttons side by side in a common frame, of which one is always chosen.
pub struct Choice<'a> {
    pub name: &'a str,
    /// For screen readers.
    pub label: &'a str,
    pub help: &'a str,
    pub chosen: bool,
}

/// Draws the choices and returns the responses to them, in order.
pub fn choose<const N: usize>(ui: &mut Ui, width: f32, choices: [Choice; N]) -> [Response; N] {
    const HEIGHT: f32 = 24.0;
    let spacing = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
    let background = ui.painter().add(egui::Shape::Noop);
    let mut area = Rect::NOTHING;
    let responses = choices.map(|choice| {
        let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::click());
        area = area.union(rect);
        response.widget_info(|| {
            WidgetInfo::selected(Role::RadioButton, true, choice.chosen, choice.label)
        });
        let (fill, color, font) = match choice.chosen {
            true => (LIGHT, PANEL, strong(12.5)),
            false if response.hovered() => (CONTROL_HOVERED, LIGHT, FontId::proportional(12.5)),
            false => (CONTROL, TEXT, FontId::proportional(12.5)),
        };
        let painter = ui.painter();
        painter.rect_filled(rect.shrink(2.0), CORNERS - 1.0, fill);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            choice.name,
            font,
            color,
        );
        draw_focus(ui, &response, rect.shrink(2.0));
        response.on_hover_text(choice.help)
    });
    ui.painter().set(
        background,
        egui::Shape::rect_filled(area, CORNERS + 1.0, CONTROL),
    );
    ui.spacing_mut().item_spacing.x = spacing;
    responses
}

/// A triangle that points right, as on a play button.
pub fn triangle(center: egui::Pos2, size: f32) -> Vec<egui::Pos2> {
    [vec2(-0.4, -0.5), vec2(0.5, 0.0), vec2(-0.4, 0.5)]
        .map(|corner: Vec2| center + size * corner)
        .to_vec()
}
