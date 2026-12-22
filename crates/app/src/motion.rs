//! The Mac's Reduce motion setting, in System Settings under Accessibility.

use objc2_app_kit::NSWorkspace;

/// Whether the user wants as little movement on the screen as possible. Asked
/// again every time, because it can be changed while the app runs.
pub fn is_reduced() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
