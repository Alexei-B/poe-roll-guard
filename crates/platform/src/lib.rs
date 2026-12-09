//! Windows integration for Roll Guard.
//!
//! Everything that talks to the operating system lives here, behind a small
//! safe interface, so that the rest of the program contains no `unsafe` code:
//!
//! * [`hooks`] observes the player's keyboard and mouse and can swallow events.
//! * [`input`] sends the game's copy shortcut.
//! * [`clipboard`] reports text that lands on the clipboard.
//! * [`window`] finds the foreground window and manages the overlay window.
//! * [`instance`] keeps a second copy of the program from starting.
//!
//! The crate is empty on other operating systems.

#![cfg(windows)]
#![allow(unsafe_code, reason = "this crate is the FFI boundary of the workspace")]

pub mod clipboard;
pub mod hooks;
pub mod input;
pub mod instance;
pub mod window;

/// An operating system facility could not be set up.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// A background thread could not be started.
    #[error("could not start a background thread: {0}")]
    Thread(#[source] std::io::Error),
    /// Windows refused to install an input hook.
    #[error("could not install the input hooks: {0}")]
    Hook(#[source] windows::core::Error),
    /// The hook thread ended before reporting whether it installed the hooks.
    #[error("the input hook thread ended unexpectedly")]
    HookThreadDied,
    /// The clipboard could not be watched.
    #[error("could not watch the clipboard: {0}")]
    Clipboard(String),
    /// The clipboard thread ended before reporting whether it started.
    #[error("the clipboard thread ended unexpectedly")]
    ClipboardThreadDied,
}
