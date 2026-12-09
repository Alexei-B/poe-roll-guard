//! The notification area icon, which is how the editor is reached and the
//! application is closed.

use std::sync::Arc;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager};

use crate::EDITOR_WINDOW;
use crate::runtime::{Runtime, Task};

const OPEN: &str = "open";
const TOGGLE: &str = "toggle";
const QUIT: &str = "quit";

pub(crate) fn build(app: &App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN, "Open rule editor", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, TOGGLE, "Toggle guarding", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &quit])?;

    let mut tray = TrayIconBuilder::new()
        .tooltip("Roll Guard")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            OPEN => show_editor(app),
            TOGGLE => toggle_guarding(app),
            QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_editor(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    tray.build(app)?;
    Ok(())
}

pub(crate) fn show_editor(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(EDITOR_WINDOW) {
        let shown =
            window.unminimize().and_then(|()| window.show()).and_then(|()| window.set_focus());
        if let Err(error) = shown {
            log::warn!("could not show the editor: {error}");
        }
    }
}

fn toggle_guarding(app: &AppHandle) {
    let runtime = app.state::<Arc<Runtime>>();
    let armed = runtime.session().is_armed();
    if runtime.session().set_armed(!armed) {
        runtime.queue(Task::Publish);
    }
}
