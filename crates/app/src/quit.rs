//! Lets the app stop the Mac from quitting it while there are unsaved changes.
//!
//! Closing the window reaches the app through egui, but Cmd+Q, Quit in the Dock
//! and logging out don't: macOS asks the application delegate, which belongs to
//! winit and never refuses. This gives that delegate an answer.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui;
use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};

static UNSAVED_CHANGES: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicBool = AtomicBool::new(false);
static CONTEXT: OnceLock<egui::Context> = OnceLock::new();

/// Call once, on the main thread, when the event loop is running.
pub fn watch(ctx: &egui::Context) {
    let mtm = MainThreadMarker::new().expect("the interface runs on the main thread");
    let delegate = NSApplication::sharedApplication(mtm)
        .delegate()
        .expect("winit has set a delegate");
    let object: &AnyObject = (*delegate).as_ref();
    let answer: extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> NSApplicationTerminateReply =
        should_terminate;
    // SAFETY: The function has the signature that AppKit documents for this
    // method, which the type encoding also states: an unsigned integer returned,
    // and the object, the selector and the application taken.
    let added = unsafe {
        class_addMethod(
            std::ptr::from_ref::<AnyClass>(object.class()).cast_mut(),
            sel!(applicationShouldTerminate:),
            std::mem::transmute::<
                extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> NSApplicationTerminateReply,
                Imp,
            >(answer),
            c"Q@:@".as_ptr(),
        )
    };
    // Better to find out after updating winit than after losing a beat.
    assert!(added.as_bool(), "winit now answers this itself");
    let _ = CONTEXT.set(ctx.clone());
}

/// Keeps the answer up to date.
pub fn set_unsaved_changes(unsaved: bool) {
    UNSAVED_CHANGES.store(unsaved, Ordering::Relaxed);
}

/// Whether the Mac has asked to quit since the last call, and was refused.
pub fn was_refused() -> bool {
    ASKED.swap(false, Ordering::Relaxed)
}

extern "C-unwind" fn should_terminate(
    _delegate: &AnyObject,
    _selector: Sel,
    _application: &AnyObject,
) -> NSApplicationTerminateReply {
    if !UNSAVED_CHANGES.load(Ordering::Relaxed) {
        return NSApplicationTerminateReply::TerminateNow;
    }
    ASKED.store(true, Ordering::Relaxed);
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
    if let Some(mtm) = MainThreadMarker::new() {
        bring_forward(mtm);
    }
    NSApplicationTerminateReply::TerminateCancel
}

/// The window may be hidden, minimized or behind others when Quit is chosen in
/// the Dock, and the question has to be seen.
fn bring_forward(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    app.unhide(None);
    for window in app.windows() {
        if window.isMiniaturized() {
            window.deminiaturize(None);
        }
    }
    #[expect(deprecated, reason = "the replacement may be ignored by macOS")]
    app.activateIgnoringOtherApps(true);
}
