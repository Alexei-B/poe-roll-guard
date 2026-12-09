//! Roll Guard: an overlay that judges rolled Path of Exile items and blocks
//! the player's clicks when they would destroy a match.
//!
//! This crate is the application shell. The logic lives in `rollguard-core`
//! and the Windows integration in `rollguard-win`; what is here starts them,
//! connects them to the two windows (the rule editor and the overlay) and
//! saves the configuration.

// Without this a console window opens next to the application in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod layout;
mod runtime;
mod storage;
mod tray;

use std::error::Error;
use std::sync::Arc;
use std::thread;

use rollguard_core::moddb::ModDb;
use rollguard_win::clipboard::ClipboardWatcher;
use rollguard_win::hooks::{InputHandler, InputHooks};
use rollguard_win::instance::SingleInstance;
use rollguard_win::window::OverlayWindow;
use tauri::plugin::TauriPlugin;
use tauri::{App, Manager, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry};
use tauri_plugin_log::TimezoneStrategy;

use crate::runtime::{Runtime, Task};
use crate::storage::ConfigFile;

pub(crate) const EDITOR_WINDOW: &str = "editor";
const OVERLAY_WINDOW: &str = "overlay";
const INSTANCE_NAME: &str = "RollGuard.SingleInstance";

/// Operating system resources that must live as long as the application.
struct Services {
    _hooks: InputHooks,
    _clipboard: ClipboardWatcher,
}

fn main() {
    // A second copy would install a second set of input hooks.
    let Some(_instance) = SingleInstance::acquire(INSTANCE_NAME) else {
        return;
    };

    let result = tauri::Builder::default()
        .plugin(log_plugin())
        .setup(|app| start(app))
        .on_window_event(|window, event| {
            // Closing the editor only hides it; the tray icon brings it back
            // and is where the application is quit.
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == EDITOR_WINDOW
            {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    log::warn!("could not hide the editor: {error}");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_mod_db,
            commands::get_config,
            commands::save_config,
            commands::get_snapshot,
            commands::validate_profiles,
            commands::evaluate_item,
            commands::set_armed,
            commands::begin_hotkey_capture,
            commands::cancel_hotkey_capture,
        ])
        .run(tauri::generate_context!());

    if let Err(error) = result {
        log::error!("Roll Guard stopped: {error}");
        std::process::exit(1);
    }
}

/// The log, with times to the millisecond: how long the game took to answer
/// a copy is what explains a rescan that went wrong.
fn log_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_log::Builder::new()
        .level(log::LevelFilter::Info)
        .format(|out, message, record| {
            let now = TimezoneStrategy::UseLocal.get_now();

            out.finish(format_args!(
                "[{} {:02}:{:02}:{:02}.{:03}][{}][{}] {message}",
                now.date(),
                now.hour(),
                now.minute(),
                now.second(),
                now.millisecond(),
                record.level(),
                record.target(),
            ));
        })
        .build()
}

fn start(app: &mut App) -> Result<(), Box<dyn Error>> {
    let db = Arc::new(ModDb::bundled()?);
    let file = ConfigFile::in_directory(app.path().app_config_dir()?);
    let (runtime, queue) = Runtime::new(db, file);
    app.manage(Arc::clone(&runtime));

    // The handle is passed as a plain number because this crate and
    // `rollguard-win` need not agree on a version of the `windows` crate.
    let overlay = open_window(app, OVERLAY_WINDOW)?;
    let overlay = OverlayWindow::adopt(overlay.hwnd()?.0 as isize);

    let worker = {
        let runtime = Arc::clone(&runtime);
        let app = app.handle().clone();
        move || runtime::work(&runtime, &app, overlay, &queue)
    };

    thread::Builder::new().name("worker".to_owned()).spawn(worker)?;

    let clipboard = {
        let runtime = Arc::clone(&runtime);
        ClipboardWatcher::start(move |text| runtime.queue(Task::Clipboard(text)))?
    };

    let hooks = InputHooks::install(runtime as Arc<dyn InputHandler>)?;
    app.manage(Services { _hooks: hooks, _clipboard: clipboard });

    tray::build(app)?;
    open_window(app, EDITOR_WINDOW)?;

    Ok(())
}

/// Creates a window described in `tauri.conf.json`.
///
/// The windows are marked there as not to be created at startup, because a
/// window starts asking for data as soon as it exists: each is opened here
/// only once everything it may ask for is in place.
fn open_window(app: &App, label: &str) -> Result<WebviewWindow, Box<dyn Error>> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == label)
        .ok_or_else(|| format!("the {label} window is missing from tauri.conf.json"))?;

    Ok(WebviewWindowBuilder::from_config(app.handle(), config)?.build()?)
}
