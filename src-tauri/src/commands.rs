//! The requests the windows can make of the backend.

#![expect(clippy::needless_pass_by_value, reason = "Tauri hands command arguments over by value")]

use std::sync::Arc;

use rollguard_core::advisor::{Advice, advise};
use rollguard_core::config::{Config, HotkeyAction};
use rollguard_core::item;
use rollguard_core::moddb::ModDb;
use rollguard_core::rules::{Problem, Profile, validate};
use rollguard_core::session::Snapshot;
use tauri::{AppHandle, Emitter, State};

use crate::runtime::{CONFIG_EVENT, Runtime, Task};

type Shared<'a> = State<'a, Arc<Runtime>>;

/// The modifiers the rule editor offers.
#[tauri::command]
pub(crate) fn get_mod_db(runtime: Shared<'_>) -> ModDb {
    (*runtime.db).clone()
}

#[tauri::command]
pub(crate) fn get_config(runtime: Shared<'_>) -> Config {
    runtime.config()
}

/// Stores a configuration and returns it as stored. Every window is told, so
/// that the overlay follows edits made in the editor.
#[tauri::command]
pub(crate) fn save_config(
    app: AppHandle,
    runtime: Shared<'_>,
    config: Config,
) -> Result<Config, String> {
    let stored = runtime.replace_config(config).map_err(|error| error.to_string())?;

    if let Err(error) = app.emit(CONFIG_EVENT, &stored) {
        log::warn!("could not announce the new configuration: {error}");
    }

    Ok(stored)
}

#[tauri::command]
pub(crate) fn get_snapshot(runtime: Shared<'_>) -> Snapshot {
    runtime.snapshot()
}

/// Lists what is wrong with each profile; an empty list means it can be used.
///
/// Takes several profiles at once because the modifier picker asks about
/// every candidate modifier when it opens.
#[tauri::command]
pub(crate) fn validate_profiles(runtime: Shared<'_>, profiles: Vec<Profile>) -> Vec<Vec<Problem>> {
    profiles.iter().map(|profile| validate(profile, &runtime.db)).collect()
}

/// Judges pasted item text against a profile, for trying rules out in the
/// editor. Has no effect on the running session.
#[tauri::command]
pub(crate) fn evaluate_item(
    runtime: Shared<'_>,
    text: String,
    profile: Profile,
) -> Result<Advice, String> {
    let item = item::parse(&text).map_err(|error| error.to_string())?;
    Ok(advise(&item, &profile, &runtime.db))
}

#[tauri::command]
pub(crate) fn set_armed(runtime: Shared<'_>, armed: bool) {
    if runtime.session().set_armed(armed) {
        runtime.queue(Task::Publish);
    }
}

/// Starts waiting for the next key press, which becomes the hotkey for `action`.
#[tauri::command]
pub(crate) fn begin_hotkey_capture(runtime: Shared<'_>, action: HotkeyAction) {
    runtime.session().begin_capture(action);
    runtime.queue(Task::Publish);
}

#[tauri::command]
pub(crate) fn cancel_hotkey_capture(runtime: Shared<'_>) {
    runtime.session().cancel_capture();
    runtime.queue(Task::Publish);
}
