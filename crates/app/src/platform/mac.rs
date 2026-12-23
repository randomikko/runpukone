//! What is particular to the Mac.

use std::path::PathBuf;

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::{self, FontData, FontTweak, Pos2, Vec2, pos2};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWorkspace};

#[path = "mac_quit.rs"]
pub mod quit;

/// The shortcut for Save as, in words.
pub const SAVE_AS_KEYS: &str = "Shift+Cmd+S";

/// Where apps keep their own files.
pub fn data_folder() -> PathBuf {
    let home = std::env::home_dir().unwrap_or_else(std::env::temp_dir);
    home.join("Library/Application Support")
}

/// The Mac's own font, if it is where it should be: an ordinary weight and a
/// strong one. It is drawn heavier than egui's, and so reads better when it is
/// small.
pub fn fonts() -> Option<[FontData; 2]> {
    let font = std::fs::read("/System/Library/Fonts/SFNS.ttf").ok()?;
    // It is needed for as long as the app runs, in two weights.
    let font: &'static [u8] = font.leak();
    Some([450.0, 650.0].map(|weight| {
        FontData::from_static(font).tweak(FontTweak {
            // The optical size is the one for small text.
            coords: VariationCoords::new([(b"wght", weight), (b"opsz", 17.0)]),
            ..FontTweak::default()
        })
    }))
}

/// The window's size is chosen to fit a Mac's screen as it is.
pub fn fit_to_screen(_ctx: &egui::Context, _size: Vec2) {}

/// Where the pointer is in the window. Asked from the Mac, because egui isn't
/// told while files are being dragged from another app.
pub fn pointer(ctx: &egui::Context) -> Option<Pos2> {
    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    let mut windows = app.windows().into_iter();
    let window = windows.find(|window| window.isVisible() && window.canBecomeMainWindow())?;
    let height = window.contentView()?.frame().size.height;
    // Counted from the bottom.
    let at = window.mouseLocationOutsideOfEventStream();
    Some(pos2(at.x as f32, (height - at.y) as f32) / ctx.zoom_factor())
}

/// Whether the user wants as little movement on the screen as possible: the
/// Reduce motion setting, in System Settings under Accessibility. Asked again
/// every time, because it can be changed while the app runs.
pub fn is_motion_reduced() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// The Mac has only one graphics card.
pub fn choose_graphics(_options: &mut eframe::NativeOptions) {}

/// The Mac needs no help with moving the window.
pub fn move_smoothly(_window: &eframe::CreationContext) {}
