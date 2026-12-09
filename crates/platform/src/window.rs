//! Window queries and overlay window handling.

use rollguard_core::gate::Point;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowTextW,
    HWND_TOPMOST, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

/// Longest window title that is read, in UTF-16 units.
const MAX_TITLE: usize = 256;

/// A rectangle on screen, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Top left corner.
    pub origin: Point,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// The window that currently has the keyboard focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundWindow {
    /// The window's title.
    pub title: String,
    /// The window's client area: the part the application draws in.
    pub client: Rect,
}

/// Describes the foreground window, if there is one.
#[must_use]
pub fn foreground_window() -> Option<ForegroundWindow> {
    // SAFETY: no requirements; returns null when no window is in the foreground.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }

    let mut title = [0u16; MAX_TITLE];
    // SAFETY: the buffer is valid and its length is passed with it. A stale
    // window handle makes the call return 0.
    let length = unsafe { GetWindowTextW(window, &mut title) };
    let title = String::from_utf16_lossy(title.get(..usize::try_from(length).ok()?)?);

    let mut client = RECT::default();
    let mut origin = POINT::default();
    // SAFETY: both pointers are to valid, writable structures. Stale window
    // handles are reported as errors.
    unsafe {
        GetClientRect(window, &raw mut client).ok()?;
        ClientToScreen(window, &raw mut origin).ok().ok()?;
    }

    Some(ForegroundWindow {
        title,
        client: Rect {
            origin: Point { x: origin.x, y: origin.y },
            width: u32::try_from(client.right - client.left).ok()?,
            height: u32::try_from(client.bottom - client.top).ok()?,
        },
    })
}

/// A window used as an overlay: always on top of the game, never focused and
/// transparent to the mouse.
#[derive(Debug, Clone, Copy)]
pub struct OverlayWindow {
    window: HWND,
}

// SAFETY: a window handle is an opaque identifier, not a pointer this code
// dereferences, and the window functions used here may be called from any
// thread.
unsafe impl Send for OverlayWindow {}
// SAFETY: as above; the handle is never mutated.
unsafe impl Sync for OverlayWindow {}

impl OverlayWindow {
    /// Turns an existing top-level window into an overlay.
    ///
    /// `raw_handle` must be the `HWND` of a window owned by this process.
    #[must_use]
    pub fn adopt(raw_handle: isize) -> Self {
        let window = HWND(raw_handle as *mut _);
        let styles = WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW;
        // None of these styles uses the sign bit, so the conversion succeeds.
        if let Ok(styles) = isize::try_from(styles.0) {
            // SAFETY: reading and writing a window's extended style has no
            // memory safety requirements; an invalid handle makes both calls fail.
            unsafe {
                let current = GetWindowLongPtrW(window, GWL_EXSTYLE);
                SetWindowLongPtrW(window, GWL_EXSTYLE, current | styles);
            }
        }

        Self { window }
    }

    /// Shows the overlay at `rect` without giving it the focus.
    pub fn show_at(&self, rect: Rect) {
        let size = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
        // SAFETY: no memory safety requirements; failures (for example a
        // destroyed window) leave nothing to clean up.
        unsafe {
            let _ = SetWindowPos(
                self.window,
                Some(HWND_TOPMOST),
                rect.origin.x,
                rect.origin.y,
                size(rect.width),
                size(rect.height),
                SWP_NOACTIVATE,
            );

            let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
        }
    }

    /// Hides the overlay.
    pub fn hide(&self) {
        // SAFETY: as in `show_at`.
        unsafe {
            let _ = ShowWindow(self.window, SW_HIDE);
        }
    }
}
