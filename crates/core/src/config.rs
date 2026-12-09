//! The persisted configuration: settings, hotkeys and rule profiles.

use std::ops::RangeInclusive;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::hotkey::{Hotkey, Key};
use crate::rules::{Profile, Rule};

/// The actions a hotkey can be bound to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HotkeyAction {
    /// Copy the item under the cursor and judge it. Only active while guarding.
    Check,
    /// Unlock the guarded item under the cursor. Only active while guarding.
    Unlock,
    /// Switch guarding on or off.
    Toggle,
}

/// The key bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Hotkeys {
    /// See [`HotkeyAction::Check`]. Shift is ignored for this binding, because
    /// Shift is held while applying currency repeatedly.
    pub check: Hotkey,
    /// See [`HotkeyAction::Unlock`].
    pub unlock: Hotkey,
    /// See [`HotkeyAction::Toggle`].
    pub toggle: Hotkey,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            check: Hotkey::plain(Key::SPACE),
            unlock: Hotkey::with_ctrl(Key::SPACE),
            toggle: Hotkey::plain(Key::F7),
        }
    }
}

impl Hotkeys {
    /// The binding for `action`.
    #[must_use]
    pub fn get(&self, action: HotkeyAction) -> Hotkey {
        match action {
            HotkeyAction::Check => self.check,
            HotkeyAction::Unlock => self.unlock,
            HotkeyAction::Toggle => self.toggle,
        }
    }

    /// Rebinds `action`.
    pub fn set(&mut self, action: HotkeyAction, hotkey: Hotkey) {
        match action {
            HotkeyAction::Check => self.check = hotkey,
            HotkeyAction::Unlock => self.unlock = hotkey,
            HotkeyAction::Toggle => self.toggle = hotkey,
        }
    }

    /// The action other than `action` that `hotkey` would collide with.
    ///
    /// Shift is not considered, since the check binding ignores it.
    #[must_use]
    pub fn conflict(&self, action: HotkeyAction, hotkey: Hotkey) -> Option<HotkeyAction> {
        [HotkeyAction::Check, HotkeyAction::Unlock, HotkeyAction::Toggle].into_iter().find(
            |other| {
                let bound = self.get(*other);

                *other != action
                    && bound.key == hotkey.key
                    && bound.ctrl == hotkey.ctrl
                    && bound.alt == hotkey.alt
            },
        )
    }
}

/// Where the overlay sits, as percentages of the game window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlayPlacement {
    /// Horizontal centre of the overlay, 0 (left) to 100 (right).
    pub x_percent: u8,
    /// Top of the overlay, 0 (top) to 100 (bottom).
    pub y_percent: u8,
}

impl Default for OverlayPlacement {
    fn default() -> Self {
        Self { x_percent: 50, y_percent: 3 }
    }
}

/// Behaviour settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The key bindings.
    pub hotkeys: Hotkeys,
    /// Whether every click on a guarded item must be followed by a check
    /// before the next click is allowed.
    pub require_check: bool,
    /// Whether an item is read again by itself after each click on it, so
    /// that the check key is not needed between rolls. The item is blocked
    /// from the click until it has been read.
    pub auto_rescan: bool,
    /// How long after a click is released the item is read again, in
    /// milliseconds: the time the game needs to apply the click and show the
    /// new modifiers.
    pub rescan_delay_ms: u32,
    /// How many more times the item is read if a reading after a click tells
    /// nothing new, because the game copied nothing or copied the item as it
    /// was before the click.
    pub rescan_retries: u8,
    /// Title of the game window. Input is only ever examined or blocked while
    /// a window with exactly this title is in the foreground.
    pub game_window_title: String,
    /// Radius around a spot where an item was read that counts as the item,
    /// in thousandths of the game window's height.
    pub guard_radius_permille: u32,
    /// How far from a spot where it was read an item may still extend, in
    /// thousandths of the game window's height. Spots this close to a guarded
    /// item are not clicked through until they have been read.
    pub item_reach_permille: u32,
    /// Radius around a known orb position that counts as the orb, in
    /// thousandths of the game window's height.
    pub orb_radius_permille: u32,
    /// Where the overlay sits.
    pub overlay: OverlayPlacement,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkeys: Hotkeys::default(),
            require_check: true,
            auto_rescan: true,
            rescan_delay_ms: 150,
            rescan_retries: 2,
            game_window_title: "Path of Exile".to_owned(),
            // An inventory cell is about 49 thousandths of the window height
            // across, so this is half its diagonal: a circle around the centre
            // of a cell that does not reach the centre of the next one.
            guard_radius_permille: 35,
            // The largest slot an item can sit in is the crafting slot of the
            // currency stash tab, about 85 by 165 thousandths of the height.
            // An inventory item of two by four cells is 98 by 196.
            item_reach_permille: 200,
            orb_radius_permille: 20,
            overlay: OverlayPlacement::default(),
        }
    }
}

impl Settings {
    /// The shortest and longest wait before an automatic rescan, in
    /// milliseconds. Anything outside is pulled to the nearest end.
    pub const RESCAN_DELAY_RANGE_MS: RangeInclusive<u32> = 30..=2000;

    /// The most further readings one click can lead to. Anything above is
    /// pulled down to it, so that one click can never set off a stream of
    /// copies.
    pub const MAX_RESCAN_RETRIES: u8 = 5;

    /// How long to wait after a click before reading the item again.
    #[must_use]
    pub fn rescan_delay(&self) -> Duration {
        let range = Self::RESCAN_DELAY_RANGE_MS;
        let millis = self.rescan_delay_ms.clamp(*range.start(), *range.end());

        Duration::from_millis(u64::from(millis))
    }

    /// How many more times to read an item whose reading told nothing new.
    #[must_use]
    pub fn rescan_retries(&self) -> u8 {
        self.rescan_retries.min(Self::MAX_RESCAN_RETRIES)
    }
}

/// Everything that is saved to disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Config {
    /// Behaviour settings.
    pub settings: Settings,
    /// The rule profiles.
    pub profiles: Vec<Profile>,
    /// Identifier of the profile in use.
    pub active_profile: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        let starter = starter_profile();

        Self {
            settings: Settings::default(),
            active_profile: Some(starter.id.clone()),
            profiles: vec![starter],
        }
    }
}

impl Config {
    /// The profile in use, if it exists.
    #[must_use]
    pub fn active(&self) -> Option<&Profile> {
        let id = self.active_profile.as_deref()?;
        self.profiles.iter().find(|profile| profile.id == id)
    }

    /// Repairs references a hand-edited file may have broken: profiles with
    /// duplicate identifiers are dropped and the active profile must exist.
    pub fn normalise(&mut self) {
        let mut seen: Vec<String> = Vec::new();
        self.profiles.retain(|profile| {
            let fresh = !seen.contains(&profile.id);
            seen.push(profile.id.clone());
            fresh
        });

        if self.active().is_none() {
            self.active_profile = self.profiles.first().map(|profile| profile.id.clone());
        }
    }
}

/// An example profile so the editor does not start empty: a Ghastly Eye Jewel
/// with high minion physical damage and one useful suffix.
fn starter_profile() -> Profile {
    let wanted = |family: &str, worst_tier| Rule::Mod { family: family.to_owned(), worst_tier };

    Profile {
        id: "starter-minion-physical".to_owned(),
        name: "Minion physical jewel".to_owned(),
        base: "ghastly-eye-jewel".to_owned(),
        rule: Rule::All {
            rules: vec![
                wanted("MinionAddedPhysicalDamage", 2),
                Rule::Any {
                    rules: vec![
                        wanted("MinionAttackAndCastSpeed", 1),
                        wanted("MinionElementalResistancesForJewel", 1),
                        wanted("MinionLifeLeech", 1),
                        wanted("MinionLifeRegeneration", 1),
                        wanted("ChanceToBlockIfDamagedRecently", 1),
                    ],
                },
            ],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moddb::ModDb;
    use crate::rules::validate;

    #[test]
    fn the_starter_profile_is_valid() {
        let config = Config::default();
        let db = ModDb::bundled().unwrap();
        assert_eq!(validate(config.active().unwrap(), &db), vec![]);
    }

    #[test]
    fn default_hotkeys_do_not_collide() {
        let hotkeys = Hotkeys::default();
        for action in [HotkeyAction::Check, HotkeyAction::Unlock, HotkeyAction::Toggle] {
            assert_eq!(hotkeys.conflict(action, hotkeys.get(action)), None);
        }
    }

    #[test]
    fn conflicts_ignore_shift() {
        let hotkeys = Hotkeys::default();
        let shifted = Hotkey { shift: true, ..hotkeys.check };

        assert_eq!(hotkeys.conflict(HotkeyAction::Toggle, shifted), Some(HotkeyAction::Check));
        assert_eq!(hotkeys.conflict(HotkeyAction::Check, shifted), None);
    }

    #[test]
    fn rebinding_changes_only_the_named_action() {
        let mut hotkeys = Hotkeys::default();
        hotkeys.set(HotkeyAction::Toggle, Hotkey::plain(Key(0x05)));

        assert_eq!(hotkeys.toggle, Hotkey::plain(Key(0x05)));
        assert_eq!(hotkeys.check, Hotkeys::default().check);
    }

    #[test]
    fn a_partial_file_is_filled_with_defaults() {
        let config: Config =
            serde_json::from_str(r#"{ "settings": { "requireCheck": false } }"#).unwrap();

        assert!(!config.settings.require_check);
        assert!(config.settings.auto_rescan);
        assert_eq!(config.settings.hotkeys, Hotkeys::default());
        assert_eq!(config.profiles, Config::default().profiles);
    }

    #[test]
    fn the_rescan_delay_is_kept_within_bounds() {
        let delay =
            |rescan_delay_ms| Settings { rescan_delay_ms, ..Settings::default() }.rescan_delay();

        assert_eq!(delay(150), Duration::from_millis(150));
        assert_eq!(delay(0), Duration::from_millis(30));
        assert_eq!(delay(u32::MAX), Duration::from_secs(2));
    }

    #[test]
    fn the_rescan_retries_are_capped() {
        let retries =
            |rescan_retries| Settings { rescan_retries, ..Settings::default() }.rescan_retries();

        assert_eq!(retries(0), 0);
        assert_eq!(retries(2), 2);
        assert_eq!(retries(u8::MAX), Settings::MAX_RESCAN_RETRIES);
    }

    #[test]
    fn the_config_round_trips_through_json() {
        let config = Config::default();
        let json = serde_json::to_string_pretty(&config).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), config);
    }

    #[test]
    fn normalise_repairs_broken_references() {
        let mut config = Config::default();
        config.profiles.push(config.profiles[0].clone());
        config.active_profile = Some("missing".to_owned());

        config.normalise();
        assert_eq!(config.profiles.len(), 1);
        assert_eq!(config.active_profile, Some(config.profiles[0].id.clone()));

        config.profiles.clear();
        config.normalise();
        assert_eq!(config.active_profile, None);
    }
}
