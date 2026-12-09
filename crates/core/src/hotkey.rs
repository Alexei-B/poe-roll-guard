//! Keys and key bindings.
//!
//! Keys are identified by their Windows virtual-key code, which also covers
//! the extra mouse buttons, and are written to the config file by name.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ts_rs::TS;

/// A key or extra mouse button, identified by its Windows virtual-key code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(pub u16);

/// Names for the keys a player is likely to bind.
const NAMED_KEYS: &[(u16, &str)] = &[
    (0x04, "MouseMiddle"),
    (0x05, "Mouse4"),
    (0x06, "Mouse5"),
    (0x08, "Backspace"),
    (0x09, "Tab"),
    (0x0D, "Enter"),
    (0x13, "Pause"),
    (0x14, "CapsLock"),
    (0x1B, "Escape"),
    (0x20, "Space"),
    (0x21, "PageUp"),
    (0x22, "PageDown"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x91, "ScrollLock"),
    (0xBA, "Semicolon"),
    (0xBB, "Equals"),
    (0xBC, "Comma"),
    (0xBD, "Minus"),
    (0xBE, "Period"),
    (0xBF, "Slash"),
    (0xC0, "Backquote"),
    (0xDB, "BracketLeft"),
    (0xDC, "Backslash"),
    (0xDD, "BracketRight"),
    (0xDE, "Quote"),
];

const DIGIT_0: u16 = 0x30;
const LETTER_A: u16 = 0x41;
const NUMPAD_0: u16 = 0x60;
const F1: u16 = 0x70;
const FUNCTION_KEYS: u16 = 24;

impl Key {
    /// The Escape key, which cancels a hotkey capture.
    pub const ESCAPE: Self = Self(0x1B);
    /// The space bar.
    pub const SPACE: Self = Self(0x20);
    /// The F7 key.
    pub const F7: Self = Self(F1 + 6);
    /// The `C` key, used for the game's copy shortcut.
    pub const C: Self = Self(LETTER_A + 2);
    /// The generic Control key.
    pub const CONTROL: Self = Self(0x11);

    /// Whether this is Shift, Control, Alt or the Windows key.
    #[must_use]
    pub fn is_modifier(self) -> bool {
        self.is_shift() || matches!(self.0, 0x11 | 0x12 | 0x5B | 0x5C | 0xA2..=0xA5)
    }

    /// Whether this is a Shift key.
    #[must_use]
    pub fn is_shift(self) -> bool {
        matches!(self.0, 0x10 | 0xA0 | 0xA1)
    }

    /// The key's name, as used in the config file and shown to the player.
    #[must_use]
    pub fn name(self) -> String {
        let code = self.0;
        let offset_char = |base: u8, from: u16| {
            u8::try_from(code - from)
                .ok()
                .and_then(|offset| base.checked_add(offset))
                .map(char::from)
        };

        if let Some((_, name)) = NAMED_KEYS.iter().find(|(named, _)| *named == code) {
            (*name).to_owned()
        } else if (DIGIT_0..DIGIT_0 + 10).contains(&code) {
            offset_char(b'0', DIGIT_0).map_or_else(String::new, String::from)
        } else if (LETTER_A..LETTER_A + 26).contains(&code) {
            offset_char(b'A', LETTER_A).map_or_else(String::new, String::from)
        } else if (NUMPAD_0..NUMPAD_0 + 10).contains(&code) {
            format!("Numpad{}", code - NUMPAD_0)
        } else if (F1..F1 + FUNCTION_KEYS).contains(&code) {
            format!("F{}", code - F1 + 1)
        } else {
            format!("Key{code}")
        }
    }

    /// Parses a name produced by [`Key::name`].
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        if let Some((code, _)) = NAMED_KEYS.iter().find(|(_, named)| *named == name) {
            return Some(Self(*code));
        }

        let numbered = |prefix: &str| name.strip_prefix(prefix)?.parse::<u16>().ok();
        if let Some(number) = numbered("Numpad").filter(|number| *number < 10) {
            return Some(Self(NUMPAD_0 + number));
        }

        if let Some(number) = numbered("F").filter(|number| (1..=FUNCTION_KEYS).contains(number)) {
            return Some(Self(F1 + number - 1));
        }

        if let Some(code) = numbered("Key").filter(|code| (1..=0xFE).contains(code)) {
            return Some(Self(code));
        }

        let mut chars = name.chars();
        match (chars.next(), chars.next()) {
            (Some(c @ '0'..='9'), None) => Some(Self(DIGIT_0 + u16::from(c as u8 - b'0'))),
            (Some(c @ 'A'..='Z'), None) => Some(Self(LETTER_A + u16::from(c as u8 - b'A'))),
            _ => None,
        }
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.name())
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::from_name(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown key name `{name}`")))
    }
}

/// Which modifier keys are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    /// A Control key is held.
    pub ctrl: bool,
    /// An Alt key is held.
    pub alt: bool,
    /// A Shift key is held.
    pub shift: bool,
}

/// How strictly a hotkey treats the Shift key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftMatch {
    /// Shift must be held exactly when the hotkey says so.
    Exact,
    /// Shift is ignored. Used for the check key, because Shift is held while
    /// applying currency repeatedly.
    Ignored,
}

/// A key together with the modifiers that must be held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Hotkey {
    /// The key, by name.
    #[ts(type = "string")]
    pub key: Key,
    /// Whether Control must be held.
    #[serde(default)]
    pub ctrl: bool,
    /// Whether Alt must be held.
    #[serde(default)]
    pub alt: bool,
    /// Whether Shift must be held.
    #[serde(default)]
    pub shift: bool,
}

impl Hotkey {
    /// A hotkey without modifiers.
    #[must_use]
    pub const fn plain(key: Key) -> Self {
        Self { key, ctrl: false, alt: false, shift: false }
    }

    /// A hotkey that needs Control.
    #[must_use]
    pub const fn with_ctrl(key: Key) -> Self {
        Self { key, ctrl: true, alt: false, shift: false }
    }

    /// Whether pressing `key` with `modifiers` held triggers this hotkey.
    #[must_use]
    pub fn matches(&self, key: Key, modifiers: Modifiers, shift: ShiftMatch) -> bool {
        self.key == key
            && self.ctrl == modifiers.ctrl
            && self.alt == modifiers.alt
            && (shift == ShiftMatch::Ignored || self.shift == modifiers.shift)
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")] {
            if held {
                write!(f, "{name} + ")?;
            }
        }

        write!(f, "{}", self.key.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_code_round_trips_through_its_name() {
        for code in 1..=0xFE {
            let key = Key(code);
            assert_eq!(Key::from_name(&key.name()), Some(key), "{}", key.name());
        }
    }

    #[test]
    fn common_keys_have_friendly_names() {
        assert_eq!(Key::SPACE.name(), "Space");
        assert_eq!(Key::F7.name(), "F7");
        assert_eq!(Key::C.name(), "C");
        assert_eq!(Key(0x35).name(), "5");
        assert_eq!(Key(0x87).name(), "F24");
        assert_eq!(Key(0x05).name(), "Mouse4");
        assert_eq!(Key(0xE8).name(), "Key232");
    }

    #[test]
    fn unknown_names_are_rejected() {
        for name in ["", "space", "F0", "F25", "Numpad10", "Key0", "Key255", "AB", "é"] {
            assert_eq!(Key::from_name(name), None, "{name}");
        }
    }

    #[test]
    fn modifier_keys_are_recognised() {
        for code in [0x10, 0x11, 0x12, 0x5B, 0x5C, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5] {
            assert!(Key(code).is_modifier(), "{code:#x}");
        }

        assert!(Key(0xA1).is_shift());
        assert!(!Key::CONTROL.is_shift());
        assert!(!Key::SPACE.is_modifier());
    }

    #[test]
    fn matching_requires_exact_control_and_alt() {
        let hotkey = Hotkey::with_ctrl(Key::SPACE);
        let ctrl = Modifiers { ctrl: true, ..Modifiers::default() };

        assert!(hotkey.matches(Key::SPACE, ctrl, ShiftMatch::Exact));
        assert!(!hotkey.matches(Key::SPACE, Modifiers::default(), ShiftMatch::Exact));
        assert!(!hotkey.matches(Key::SPACE, Modifiers { alt: true, ..ctrl }, ShiftMatch::Exact));
        assert!(!hotkey.matches(Key::F7, ctrl, ShiftMatch::Exact));
    }

    #[test]
    fn shift_can_be_ignored() {
        let hotkey = Hotkey::plain(Key::SPACE);
        let shift = Modifiers { shift: true, ..Modifiers::default() };

        assert!(!hotkey.matches(Key::SPACE, shift, ShiftMatch::Exact));
        assert!(hotkey.matches(Key::SPACE, shift, ShiftMatch::Ignored));
    }

    #[test]
    fn hotkeys_display_and_serialise_readably() {
        let hotkey = Hotkey { key: Key::SPACE, ctrl: true, alt: false, shift: true };
        assert_eq!(hotkey.to_string(), "Ctrl + Shift + Space");

        let json = serde_json::to_value(hotkey).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "key": "Space", "ctrl": true, "alt": false, "shift": true })
        );

        let parsed: Hotkey = serde_json::from_value(serde_json::json!({ "key": "F7" })).unwrap();
        assert_eq!(parsed, Hotkey::plain(Key::F7));
        assert!(serde_json::from_value::<Hotkey>(serde_json::json!({ "key": "Nope" })).is_err());
    }
}
