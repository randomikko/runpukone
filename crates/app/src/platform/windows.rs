//! What is particular to Windows.

use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use eframe::egui::{self, FontData, Pos2, Vec2, ViewportCommand, pos2, vec2};
use eframe::egui_wgpu::WgpuSetup;
use eframe::wgpu::Adapter;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{RDW_INTERNALPAINT, RedrawWindow};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetCursorPos, HTCAPTION, SC_MOVE, SPI_GETCLIENTAREAANIMATION, SPI_GETWORKAREA,
    SystemParametersInfoW, WM_NCLBUTTONDOWN, WM_PAINT, WM_SYSCOMMAND,
};
use windows_sys::core::BOOL;

/// The shortcut for Save as, in words.
pub const SAVE_AS_KEYS: &str = "Ctrl+Shift+S";

/// Where apps keep their own files.
pub fn data_folder() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, Into::into)
}

/// Windows' own font, if it is where it should be: an ordinary weight and a
/// strong one.
pub fn fonts() -> Option<[FontData; 2]> {
    let windows = std::env::var_os("SystemRoot")?;
    let folder = Path::new(&windows).join("Fonts");
    let font = |name| Some(FontData::from_owned(std::fs::read(folder.join(name)).ok()?));
    Some([font("segoeui.ttf")?, font("seguisb.ttf")?])
}

/// Draws everything smaller if a window of this size wouldn't fit on the screen.
/// It doesn't on many laptops, whose screens are 720 points high.
pub fn fit_to_screen(ctx: &egui::Context, size: Vec2) {
    /// The title bar and the edges of the window.
    const FRAME: Vec2 = vec2(16.0, 40.0);
    let mut area = RECT::default();
    // SAFETY: This setting is written to a `RECT`, which `area` is.
    let known = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0) };
    if known == 0 {
        return;
    }
    // SAFETY: It takes nothing and always succeeds.
    let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let corner = pos2(area.left as f32, area.top as f32) / scale;
    let area = vec2(
        (area.right - area.left) as f32,
        (area.bottom - area.top) as f32,
    ) / scale;
    let zoom = ((area - FRAME) / size).min_elem();
    if zoom < 1.0 {
        ctx.set_zoom_factor(zoom);
        // Counted in the smaller points.
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(size));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(corner / zoom));
    }
}

/// Where the pointer is in the window. Asked from Windows, because egui isn't
/// told while files are being dragged from another app.
pub fn pointer(ctx: &egui::Context) -> Option<Pos2> {
    let mut at = POINT::default();
    // SAFETY: It only writes to `at`.
    if unsafe { GetCursorPos(&raw mut at) } == 0 {
        return None;
    }
    let on_screen = pos2(at.x as f32, at.y as f32) / ctx.pixels_per_point();
    let window = ctx.input(|input| input.viewport().inner_rect)?;
    Some((on_screen - window.min).to_pos2())
}

/// Whether the user wants as little movement on the screen as possible: the
/// Animation effects setting, under Accessibility. Asked again every time,
/// because it can be changed while the app runs.
pub fn is_motion_reduced() -> bool {
    let mut animated: BOOL = 1;
    // SAFETY: This setting is written to a `BOOL`, which `animated` is.
    let known = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animated).cast(), 0)
    };
    known != 0 && animated == 0
}

/// Draws with the graphics card that the main screen is connected to, which
/// Windows lists first. egui would look for the fastest one, and for that open
/// all of them a second time.
pub fn choose_graphics(options: &mut eframe::NativeOptions) {
    let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup else {
        return;
    };
    setup.native_adapter_selector = Some(Arc::new(|cards, surface| {
        let usable = |card: &&Adapter| surface.is_none_or(|it| card.is_surface_supported(it));
        let card = cards.iter().find(usable).cloned();
        card.ok_or("no graphics card can draw the window".into())
    }));
}

/// Stops drawing while the user moves the window. Windows then runs a loop of its
/// own on this thread, and the window follows the pointer only in between frames,
/// so it would lag behind: <https://github.com/rust-windowing/winit/issues/4708>.
/// Asking egui for fewer frames isn't enough, as each movement of the mouse makes
/// it draw one.
pub fn move_smoothly(window: &impl HasWindowHandle) {
    let Ok(RawWindowHandle::Win32(window)) = window.window_handle().map(|handle| handle.as_raw())
    else {
        return;
    };
    // SAFETY: The window is there, and belongs to this thread. If this fails, the
    // window only lags.
    unsafe { SetWindowSubclass(window.hwnd.get() as HWND, Some(watch_moves), 1, 0) };
}

/// Gets the window's messages before winit does.
unsafe extern "system" fn watch_moves(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    static MOVING: AtomicBool = AtomicBool::new(false);
    /// The lowest bits of a command are for Windows' own use.
    const COMMAND: WPARAM = 0xfff0;
    // Pressing the title bar leads to the command to move, which can also come from
    // the window's menu.
    let moves = match message {
        WM_NCLBUTTONDOWN => wparam == HTCAPTION as WPARAM,
        WM_SYSCOMMAND => wparam & COMMAND == SC_MOVE as WPARAM,
        _ => false,
    };
    // SAFETY: The arguments are passed on as they came.
    unsafe {
        match message {
            // This returns once the window has been let go.
            _ if moves => {
                let moving = MOVING.swap(true, Relaxed);
                let result = DefSubclassProc(window, message, wparam, lparam);
                MOVING.store(moving, Relaxed);
                // The frames that were asked for meanwhile, as one.
                RedrawWindow(window, null(), std::ptr::null_mut(), RDW_INTERNALPAINT);
                result
            }
            // Tells Windows that there is nothing left to draw.
            WM_PAINT if MOVING.load(Relaxed) => DefWindowProcW(window, message, wparam, lparam),
            _ => DefSubclassProc(window, message, wparam, lparam),
        }
    }
}

/// Closing the window, also from the taskbar, reaches the app through egui. When
/// the user signs out, Windows doesn't wait for an answer, and the next start
/// offers unsaved work back as after a crash.
pub mod quit {
    use eframe::egui;

    pub fn watch(_ctx: &egui::Context) {}

    pub fn set_unsaved_changes(_unsaved: bool) {}

    pub fn was_refused() -> bool {
        false
    }
}
