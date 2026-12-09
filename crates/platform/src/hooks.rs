//! Low-level keyboard and mouse hooks.
//!
//! Windows calls a low-level hook for every input event in the session, before
//! the event reaches any application, and lets the hook swallow it. The hooks
//! here translate those calls into [`KeyEvent`]s and [`MouseEvent`]s, hand them
//! to an [`InputHandler`] and swallow the event when the handler says so. They
//! never create input.
//!
//! Hook procedures run on the thread that installed them, while that thread
//! pumps messages. This module owns such a thread. Windows silently removes a
//! low-level hook whose procedure is too slow, so handlers must return quickly
//! and must never block.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use rollguard_core::gate::{Decision, Point};
use rollguard_core::hotkey::{Key, Modifiers};
use rollguard_core::session::{KeyEvent, MouseButton, MouseEvent};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    GetCursorPos, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLMHF_INJECTED,
    MSG, MSLLHOOKSTRUCT, PostThreadMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_QUIT, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SYSKEYDOWN, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

use crate::PlatformError;

/// Virtual-key codes Windows assigns to the extra mouse buttons.
const KEY_MOUSE_MIDDLE: Key = Key(0x04);
const KEY_MOUSE_4: Key = Key(0x05);
const KEY_MOUSE_5: Key = Key(0x06);

/// Receives input events on the hook thread.
///
/// Every method must return quickly and must not block: all keyboard and mouse
/// input of the whole desktop waits while a handler runs.
pub trait InputHandler: Send + Sync + 'static {
    /// A key, or one of the extra mouse buttons, went down or up.
    fn on_key(&self, event: KeyEvent) -> Decision;
    /// The left or right mouse button went down or up.
    fn on_mouse(&self, event: MouseEvent) -> Decision;
    /// A different window may have come to the foreground.
    fn on_foreground_changed(&self);
}

thread_local! {
    /// The handler of the hooks installed by this thread.
    static HANDLER: RefCell<Option<Arc<dyn InputHandler>>> = const { RefCell::new(None) };
}

/// Installed input hooks. Dropping this removes them.
#[derive(Debug)]
pub struct InputHooks {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl InputHooks {
    /// Installs the hooks on a new thread and starts delivering events.
    pub fn install(handler: Arc<dyn InputHandler>) -> Result<Self, PlatformError> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("input-hooks".to_owned())
            .spawn(move || run(&handler, &ready_tx))
            .map_err(PlatformError::Thread)?;

        let thread_id = ready_rx.recv().map_err(|_| PlatformError::HookThreadDied)??;
        Ok(Self { thread_id, thread: Some(thread) })
    }
}

impl Drop for InputHooks {
    fn drop(&mut self) {
        // SAFETY: posting a thread message has no memory safety requirements;
        // it fails harmlessly if the thread is already gone.
        let posted = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if posted.is_ok()
            && let Some(thread) = self.thread.take()
        {
            // The thread only ends by leaving its message loop; a panic in it
            // has nothing useful to add here.
            let _ = thread.join();
        }
    }
}

/// Body of the hook thread: install, pump messages until `WM_QUIT`, uninstall.
fn run(handler: &Arc<dyn InputHandler>, ready: &mpsc::Sender<Result<u32, PlatformError>>) {
    let hooks = match Installed::new() {
        Ok(hooks) => hooks,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };

    HANDLER.with(|slot| *slot.borrow_mut() = Some(Arc::clone(handler)));
    // SAFETY: no requirements; returns the calling thread's identifier.
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    handler.on_foreground_changed();

    let mut message = MSG::default();
    // SAFETY: `message` is a valid, writable MSG for the duration of each call.
    // GetMessageW returns 0 for WM_QUIT and -1 on failure; both end the loop.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: `message` was filled in by GetMessageW above.
        unsafe {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }

    drop(hooks);
    HANDLER.with(|slot| *slot.borrow_mut() = None);
}

/// The hook handles, removed again on drop.
struct Installed {
    keyboard: HHOOK,
    mouse: HHOOK,
    foreground: HWINEVENTHOOK,
}

impl Installed {
    fn new() -> Result<Self, PlatformError> {
        // SAFETY: a null module name asks for the handle of this executable.
        let module = unsafe { GetModuleHandleW(None) }.map_err(PlatformError::Hook)?;
        // SAFETY: the procedure is a valid `extern "system"` function for the
        // whole life of the program, and the hook is removed in `drop`.
        let keyboard = unsafe {
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), Some(module.into()), 0)
        }
        .map_err(PlatformError::Hook)?;

        // SAFETY: as above.
        let mouse =
            unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(module.into()), 0) }
                .map_err(|error| {
                    // SAFETY: `keyboard` was returned by SetWindowsHookExW just now.
                    let _ = unsafe { UnhookWindowsHookEx(keyboard) };
                    PlatformError::Hook(error)
                })?;

        // SAFETY: the callback is a valid `extern "system"` function, and with
        // WINEVENT_OUTOFCONTEXT it is called on this thread from its message
        // loop. A null return only means foreground changes go unnoticed.
        let foreground = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND,
                None,
                Some(foreground_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };

        Ok(Self { keyboard, mouse, foreground })
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        // SAFETY: the handles were returned by the matching install calls and
        // are removed exactly once. Failure leaves nothing to clean up.
        unsafe {
            let _ = UnhookWindowsHookEx(self.keyboard);
            let _ = UnhookWindowsHookEx(self.mouse);
            if !self.foreground.is_invalid() {
                let _ = UnhookWinEvent(self.foreground);
            }
        }
    }
}

/// Runs `call` with this thread's handler. A missing or panicking handler lets
/// the event through: a bug here must never eat the player's input.
fn dispatch(call: impl FnOnce(&dyn InputHandler) -> Decision) -> Decision {
    HANDLER.with(|slot| {
        let slot = slot.borrow();
        let Some(handler) = slot.as_deref() else {
            return Decision::Pass;
        };

        catch_unwind(AssertUnwindSafe(|| call(handler))).unwrap_or(Decision::Pass)
    })
}

fn is_held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: no requirements. The sign bit is set while the key is down.
    unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
}

fn modifiers() -> Modifiers {
    Modifiers { ctrl: is_held(VK_CONTROL), alt: is_held(VK_MENU), shift: is_held(VK_SHIFT) }
}

fn point(point: POINT) -> Point {
    Point { x: point.x, y: point.y }
}

/// The cursor position in screen pixels.
#[must_use]
pub fn cursor_position() -> Option<Point> {
    let mut position = POINT::default();
    // SAFETY: `position` is a valid, writable POINT.
    unsafe { GetCursorPos(&raw mut position) }.ok().map(|()| point(position))
}

/// The message identifier a hook procedure receives in `wparam`.
fn message_id(wparam: WPARAM) -> u32 {
    u32::try_from(wparam.0).unwrap_or(0)
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if u32::try_from(code) == Ok(HC_ACTION) {
        // SAFETY: for HC_ACTION Windows passes a pointer to a KBDLLHOOKSTRUCT
        // that is valid for the duration of this call.
        let info = unsafe { *(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if let Ok(code) = u16::try_from(info.vkCode) {
            let message = message_id(wparam);
            let event = KeyEvent {
                key: Key(code),
                pressed: message == WM_KEYDOWN || message == WM_SYSKEYDOWN,
                injected: info.flags.contains(LLKHF_INJECTED),
                modifiers: modifiers(),
                cursor: cursor_position().unwrap_or(Point { x: 0, y: 0 }),
            };

            if dispatch(|handler| handler.on_key(event)) == Decision::Block {
                return LRESULT(1);
            }
        }
    }

    // SAFETY: forwards the unmodified arguments Windows gave this procedure.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if u32::try_from(code) == Ok(HC_ACTION) {
        // Movement and wheel events are by far the most frequent; `translate`
        // rejects them without looking at the event data.
        let message = message_id(wparam);
        if let Some(kind) = MouseKind::of(message) {
            // SAFETY: for HC_ACTION Windows passes a pointer to an MSLLHOOKSTRUCT
            // that is valid for the duration of this call.
            let info = unsafe { *(lparam.0 as *const MSLLHOOKSTRUCT) };
            if dispatch_mouse(kind, &info) == Decision::Block {
                return LRESULT(1);
            }
        }
    }

    // SAFETY: forwards the unmodified arguments Windows gave this procedure.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// The mouse messages the handler is told about.
#[derive(Clone, Copy)]
enum MouseKind {
    Button(MouseButton, bool),
    Middle(bool),
    Extra(bool),
}

impl MouseKind {
    fn of(message: u32) -> Option<Self> {
        Some(match message {
            WM_LBUTTONDOWN => Self::Button(MouseButton::Left, true),
            WM_LBUTTONUP => Self::Button(MouseButton::Left, false),
            WM_RBUTTONDOWN => Self::Button(MouseButton::Right, true),
            WM_RBUTTONUP => Self::Button(MouseButton::Right, false),
            WM_MBUTTONDOWN => Self::Middle(true),
            WM_MBUTTONUP => Self::Middle(false),
            WM_XBUTTONDOWN => Self::Extra(true),
            WM_XBUTTONUP => Self::Extra(false),
            _ => return None,
        })
    }
}

fn dispatch_mouse(kind: MouseKind, info: &MSLLHOOKSTRUCT) -> Decision {
    let cursor = point(info.pt);
    let as_key = |key: Key, pressed: bool| KeyEvent {
        key,
        pressed,
        injected: info.flags & LLMHF_INJECTED != 0,
        modifiers: modifiers(),
        cursor,
    };

    match kind {
        // Left and right clicks are judged even when software injected them:
        // letting another program click through a lock would defeat the gate.
        MouseKind::Button(button, pressed) => {
            let event = MouseEvent { button, pressed, cursor, shift: is_held(VK_SHIFT) };
            dispatch(|handler| handler.on_mouse(event))
        }
        MouseKind::Middle(pressed) => {
            dispatch(|handler| handler.on_key(as_key(KEY_MOUSE_MIDDLE, pressed)))
        }
        MouseKind::Extra(pressed) => {
            // The high word of `mouseData` says which extra button it was.
            let key = match info.mouseData >> 16 {
                1 => KEY_MOUSE_4,
                2 => KEY_MOUSE_5,
                _ => return Decision::Pass,
            };

            dispatch(|handler| handler.on_key(as_key(key, pressed)))
        }
    }
}

unsafe extern "system" fn foreground_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    // The range registered above includes events of no interest. A minimised
    // window being restored does not always raise a foreground event, so the
    // end of minimising counts as a possible change as well.
    if event == EVENT_SYSTEM_FOREGROUND || event == EVENT_SYSTEM_MINIMIZEEND {
        dispatch(|handler| {
            handler.on_foreground_changed();
            Decision::Pass
        });
    }
}
