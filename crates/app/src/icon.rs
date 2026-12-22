//! The app's icon in the Dock, drawn here because there is no app bundle yet that
//! could hold a file: a corner of the grid with a few steps on.

use eframe::egui::{Color32, IconData};

use crate::ui::look::{ACCENT, PANEL};

const SIZE: usize = 256;
const STEP: Color32 = Color32::from_rgb(0x3d, 0x41, 0x49);
/// Which steps are on.
const STEPS: [[bool; 3]; 3] = [
    [true, false, false],
    [false, true, true],
    [true, false, true],
];

pub fn icon() -> IconData {
    /// Points in each direction to look at in every pixel, for smooth edges.
    const SAMPLES: usize = 4;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut sum = [0.0; 4];
            for sample in 0..SAMPLES * SAMPLES {
                let offset = |i: usize| (i as f32 + 0.5) / SAMPLES as f32;
                let at = [
                    x as f32 + offset(sample % SAMPLES),
                    y as f32 + offset(sample / SAMPLES),
                ];
                if let Some(color) = color_at(at) {
                    let [r, g, b, _] = color.to_array();
                    for (sum, part) in sum.iter_mut().zip([r, g, b, 255]) {
                        *sum += f32::from(part);
                    }
                }
            }
            // The colour is the average of the points that are inside.
            let inside = (sum[3] / 255.0).max(1.0);
            let alpha = sum[3] / (SAMPLES * SAMPLES) as f32;
            rgba.extend(
                [sum[0] / inside, sum[1] / inside, sum[2] / inside, alpha].map(|v| v as u8),
            );
        }
    }
    IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

/// The colour at a point, or `None` outside the icon.
fn color_at(at: [f32; 2]) -> Option<Color32> {
    // The Mac's icons leave a tenth of their size free on every side.
    if !in_square(at, [128.0, 128.0], 206.0, 46.0) {
        return None;
    }
    for (row, steps) in STEPS.iter().enumerate() {
        for (column, on) in steps.iter().enumerate() {
            let center = [column, row].map(|i| 128.0 + 54.0 * (i as f32 - 1.0));
            if in_square(at, center, 44.0, 7.0) {
                return Some(if *on { ACCENT } else { STEP });
            }
        }
    }
    Some(PANEL)
}

/// Whether a point is in a square with rounded corners.
fn in_square(at: [f32; 2], center: [f32; 2], size: f32, corner: f32) -> bool {
    let [x, y] = [0, 1].map(|i| ((at[i] - center[i]).abs() - (size / 2.0 - corner)).max(0.0));
    x.hypot(y) <= corner
}
