//! The one piece of input this program ever generates: the game's own
//! "copy item" shortcut, Ctrl+C.
//!
//! It is sent for an action of the player's: once in place of a press of the
//! check key, once in place of a click on a spot that has to be read first,
//! and after a click of theirs on a guarded item, to read what that click
//! made of it. Copying an item's description to the clipboard is a
//! client-side action that changes nothing in the game; it is the same thing
//! price-checking overlays do.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_C, VK_CONTROL,
};

fn key_input(key: VIRTUAL_KEY, pressed: bool) -> INPUT {
    // SAFETY: no requirements; translates a key code to a hardware scan code.
    let scan = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) };

    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: u16::try_from(scan).unwrap_or(0),
                dwFlags: if pressed { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Sends Ctrl+C to the foreground window. Returns whether Windows accepted it.
///
/// If the player is already holding Control, only `C` is tapped, so that their
/// key is not released behind their back.
#[must_use]
pub fn send_copy_shortcut() -> bool {
    // SAFETY: no requirements. The sign bit is set while the key is down.
    let ctrl_held = unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) < 0 };

    let mut inputs = Vec::with_capacity(4);
    if !ctrl_held {
        inputs.push(key_input(VK_CONTROL, true));
    }

    inputs.push(key_input(VK_C, true));
    inputs.push(key_input(VK_C, false));

    if !ctrl_held {
        inputs.push(key_input(VK_CONTROL, false));
    }

    let size = i32::try_from(size_of::<INPUT>()).unwrap_or(0);
    // SAFETY: `inputs` is a slice of fully initialised INPUT structures and
    // `size` is the size of one of them.
    let sent = unsafe { SendInput(&inputs, size) };
    usize::try_from(sent) == Ok(inputs.len())
}
