//! Watches the clipboard for text.

use std::sync::{Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use clipboard_win::{Monitor, get_clipboard_string};

use crate::PlatformError;

/// A running clipboard watcher. Dropping it stops the watcher.
pub struct ClipboardWatcher {
    /// Dropping this asks the watcher thread to stop. It may be sent between
    /// threads but not shared, and the mutex is what lets the watcher as a
    /// whole be shared.
    shutdown: Mutex<Option<clipboard_win::monitor::Shutdown>>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for ClipboardWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClipboardWatcher").finish_non_exhaustive()
    }
}

impl ClipboardWatcher {
    /// Calls `on_text` on a background thread whenever text is put on the
    /// clipboard. Windows notifies of changes, so nothing is polled.
    pub fn start(on_text: impl Fn(String) + Send + 'static) -> Result<Self, PlatformError> {
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread = thread::Builder::new()
            .name("clipboard-watcher".to_owned())
            .spawn(move || {
                // The monitor owns a window, which must live on this thread.
                let mut monitor = match Monitor::new() {
                    Ok(monitor) => monitor,
                    Err(error) => {
                        let _ = ready_tx.send(Err(PlatformError::Clipboard(error.to_string())));
                        return;
                    }
                };

                let _ = ready_tx.send(Ok(monitor.shutdown_channel()));

                // `recv` blocks until the clipboard changes (`true`) or the
                // watcher is shut down (`false`).
                while let Ok(true) = monitor.recv() {
                    // Not every clipboard change is text; those are skipped.
                    if let Ok(text) = get_clipboard_string() {
                        on_text(text);
                    }
                }
            })
            .map_err(PlatformError::Thread)?;

        let shutdown = ready_rx.recv().map_err(|_| PlatformError::ClipboardThreadDied)??;
        Ok(Self { shutdown: Mutex::new(Some(shutdown)), thread: Some(thread) })
    }
}

impl Drop for ClipboardWatcher {
    fn drop(&mut self) {
        drop(self.shutdown.get_mut().unwrap_or_else(PoisonError::into_inner).take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
