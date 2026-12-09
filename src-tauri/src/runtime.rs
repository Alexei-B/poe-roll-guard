//! The running application: shared state, the input handler and the worker
//! thread that carries out everything slower than a pass/block decision.
//!
//! Threads:
//!
//! * The **hook thread** (owned by `rollguard-win`) calls [`Runtime`]'s
//!   [`InputHandler`] methods for every key and mouse button event. They take
//!   the session lock for a moment, decide, and queue any follow-up work.
//! * The **clipboard thread** queues copied text.
//! * The **worker thread** ([`work`]) drains the queue: it sends the copy
//!   shortcut, feeds clipboard text to the session, tracks the game window,
//!   keeps the two timers (the wait before a rescan, and the wait for a copy
//!   to arrive) and pushes state to the windows.
//! * Tauri's own threads run the commands in `commands.rs`.
//!
//! The session lock is never held across anything that can block.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rollguard_core::advisor::Verdict;
use rollguard_core::config::{Config, HotkeyAction};
use rollguard_core::gate::{Decision, Point};
use rollguard_core::hotkey::Hotkey;
use rollguard_core::moddb::ModDb;
use rollguard_core::session::{
    Effects, KeyEvent, MouseButton, MouseEvent, Reaction, Session, Snapshot,
};
use rollguard_win::hooks::{InputHandler, cursor_position};
use rollguard_win::input::send_copy_shortcut;
use rollguard_win::window::{OverlayWindow, Rect, foreground_window};
use tauri::{AppHandle, Emitter};

use crate::layout::overlay_rect;
use crate::storage::{ConfigFile, SaveError};

/// Event carrying a [`Snapshot`] to the windows.
pub(crate) const SNAPSHOT_EVENT: &str = "snapshot";
/// Event carrying the [`Config`] to the windows after the backend changed it.
pub(crate) const CONFIG_EVENT: &str = "config";

/// How long the game gets to put the item on the clipboard after a check.
const COPY_TIMEOUT: Duration = Duration::from_millis(400);

/// Work for the worker thread.
#[derive(Debug)]
pub(crate) enum Task {
    /// Push the current state to the windows.
    Publish,
    /// The player pressed the check key, or clicked a spot that has to be
    /// read before clicks on it can be judged: send the copy shortcut.
    CopyItem,
    /// The player's click on a checked item was released: read the item
    /// again once the game has had time to apply the click.
    Rescan,
    /// Text landed on the clipboard.
    Clipboard(String),
    /// The foreground window, or the settings that interpret it, changed.
    ForegroundChanged,
    /// The player bound a hotkey from the editor.
    HotkeyCaptured(HotkeyAction, Hotkey),
    /// The left button was pressed while guarding: write it to the log,
    /// which is where "why was my click blocked?" and "why was it not?" get
    /// answered.
    Pressed(MouseEvent, Reaction),
}

/// State shared by every thread.
#[derive(Debug)]
pub(crate) struct Runtime {
    pub(crate) db: Arc<ModDb>,
    session: Mutex<Session>,
    config: Mutex<Config>,
    file: ConfigFile,
    tasks: mpsc::Sender<Task>,
}

impl Runtime {
    /// Creates the shared state and the queue its worker will drain.
    pub(crate) fn new(db: Arc<ModDb>, file: ConfigFile) -> (Arc<Self>, mpsc::Receiver<Task>) {
        let config = file.load();
        let session = Session::new(Arc::clone(&db), &config);
        let (tasks, queue) = mpsc::channel();
        let runtime =
            Self { db, session: Mutex::new(session), config: Mutex::new(config), file, tasks };
        (Arc::new(runtime), queue)
    }

    /// Locks the session. A panic on another thread must not take the input
    /// handler down with it, so a poisoned lock is used as it is.
    pub(crate) fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn config(&self) -> Config {
        self.config.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        self.session().snapshot()
    }

    /// Queues work. The worker lives as long as the application, so a failed
    /// send can only happen during shutdown, when the work no longer matters.
    pub(crate) fn queue(&self, task: Task) {
        let _ = self.tasks.send(task);
    }

    /// Adopts and saves a configuration, returning it as stored.
    pub(crate) fn replace_config(&self, mut config: Config) -> Result<Config, SaveError> {
        config.normalise();
        self.file.save(&config)?;
        self.session().apply_config(&config);
        *self.config.lock().unwrap_or_else(PoisonError::into_inner) = config.clone();
        // The game window title or the overlay placement may have changed.
        self.queue(Task::ForegroundChanged);
        Ok(config)
    }

    fn follow_up(&self, effects: Effects) {
        if effects.copy_item {
            self.queue(Task::CopyItem);
        }

        if effects.rescan {
            self.queue(Task::Rescan);
        }

        if let Some((action, hotkey)) = effects.captured {
            self.queue(Task::HotkeyCaptured(action, hotkey));
        }

        if effects.changed {
            self.queue(Task::Publish);
        }
    }
}

impl InputHandler for Runtime {
    fn on_key(&self, event: KeyEvent) -> Decision {
        let reaction = self.session().on_key(event);
        self.follow_up(reaction.effects);
        reaction.decision
    }

    fn on_mouse(&self, event: MouseEvent) -> Decision {
        let (reaction, guarding) = {
            let mut session = self.session();
            (session.on_mouse(event), session.is_guarding())
        };

        // Writing to the log is left to the worker: this thread must not wait.
        if guarding && event.pressed && event.button == MouseButton::Left {
            self.queue(Task::Pressed(event, reaction));
        }

        self.follow_up(reaction.effects);
        reaction.decision
    }

    fn on_foreground_changed(&self) {
        self.queue(Task::ForegroundChanged);
    }
}

/// The moments the worker is waiting for.
#[derive(Debug, Default)]
struct Timers {
    /// When the item of a let-through click is to be read again.
    rescan_at: Option<Instant>,
    /// When a copy that was sent is given up on.
    copy_deadline: Option<Instant>,
}

impl Timers {
    /// The earliest moment anything is due.
    fn next(&self) -> Option<Instant> {
        [self.rescan_at, self.copy_deadline].into_iter().flatten().min()
    }
}

/// Body of the worker thread. Returns when every sender of `queue` is gone.
pub(crate) fn work(
    runtime: &Runtime,
    app: &AppHandle,
    overlay: OverlayWindow,
    queue: &mpsc::Receiver<Task>,
) {
    let mut timers = Timers::default();

    loop {
        // Checked on every round, so that a busy queue cannot hold a timer up.
        on_time(runtime, app, &mut timers);

        let task = match timers.next() {
            None => match queue.recv() {
                Ok(task) => task,
                Err(mpsc::RecvError) => return,
            },
            Some(moment) => {
                match queue.recv_timeout(moment.saturating_duration_since(Instant::now())) {
                    Ok(task) => task,
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => continue,
                }
            }
        };

        match task {
            Task::Publish => publish(runtime, app),
            Task::CopyItem => {
                // The session has dropped any rescan in favour of this check.
                timers.rescan_at = None;
                log::info!("check key, or click on an unread spot: sending the copy shortcut");
                copy_item(runtime, app, &mut timers);
            }
            Task::Rescan => {
                log::info!("left button released: the item will be read again");
                await_rescan(runtime, &mut timers);
            }
            Task::Pressed(event, reaction) => {
                let Point { x, y } = event.cursor;
                let (lock, unread) = {
                    let session = runtime.session();
                    (session.lock_at(event.cursor), session.is_unread(event.cursor))
                };

                let spot = match lock {
                    Some(lock) => format!("a guarded item, now {lock:?}"),
                    None if unread => "an unread spot near a guarded item".to_owned(),
                    None => "nothing that is guarded".to_owned(),
                };

                log::info!(
                    "left press at ({x}, {y}), shift {}: {:?}, on {spot}",
                    event.shift,
                    reaction.decision,
                );
            }
            Task::Clipboard(text) => {
                let effects = on_clipboard(runtime, &text);

                if effects.rescan {
                    timers.copy_deadline = None;
                    await_rescan(runtime, &mut timers);
                }

                if effects.changed {
                    timers.copy_deadline = None;
                    publish(runtime, app);
                }
            }
            Task::ForegroundChanged => {
                track_game_window(runtime, overlay);
                publish(runtime, app);
            }
            Task::HotkeyCaptured(action, hotkey) => {
                let mut config = runtime.config();
                config.settings.hotkeys.set(action, hotkey);
                match runtime.replace_config(config) {
                    Ok(config) => emit(app, CONFIG_EVENT, &config),
                    Err(error) => log::error!("could not save the new hotkey: {error}"),
                }

                publish(runtime, app);
            }
        }
    }
}

/// Acts on the timers that have run out.
fn on_time(runtime: &Runtime, app: &AppHandle, timers: &mut Timers) {
    let now = Instant::now();

    if timers.rescan_at.is_some_and(|moment| moment <= now) {
        timers.rescan_at = None;

        if runtime.session().rescan_due() {
            log::info!("rescan: sending the copy shortcut");
            copy_item(runtime, app, timers);
        } else {
            // The rescan was called off; the overlay may still say "reading".
            log::info!("rescan: called off");
            publish(runtime, app);
        }
    }

    if timers.copy_deadline.is_some_and(|moment| moment <= now) {
        timers.copy_deadline = None;
        log::info!("nothing was copied within {COPY_TIMEOUT:?}");
        nothing_copied(runtime, app, timers);
    }
}

/// Starts the wait before the item of a click is read, or read once more.
fn await_rescan(runtime: &Runtime, timers: &mut Timers) {
    let delay = runtime.config().settings.rescan_delay();
    timers.rescan_at = Some(Instant::now() + delay);
}

/// Sends the copy shortcut, once, and starts waiting for the item to arrive.
fn copy_item(runtime: &Runtime, app: &AppHandle, timers: &mut Timers) {
    if send_copy_shortcut() {
        timers.copy_deadline = Some(Instant::now() + COPY_TIMEOUT);
        return;
    }

    log::warn!("Windows did not accept the copy shortcut");
    timers.copy_deadline = None;
    nothing_copied(runtime, app, timers);
}

/// Tells the session that a copy produced nothing, and does what it asks.
fn nothing_copied(runtime: &Runtime, app: &AppHandle, timers: &mut Timers) {
    let effects = runtime.session().on_copy_timeout();

    if effects.rescan {
        log::info!("rescan: the item will be read once more");
        await_rescan(runtime, timers);
    }

    if effects.changed {
        publish(runtime, app);
    }
}

/// Feeds copied text to the session and returns what it asks for.
fn on_clipboard(runtime: &Runtime, text: &str) -> Effects {
    let cursor = cursor_position().unwrap_or(Point { x: 0, y: 0 });
    let mut session = runtime.session();
    let effects = session.on_clipboard(text, cursor);
    let snapshot = session.snapshot();
    drop(session);

    let Point { x, y } = cursor;

    if effects.rescan {
        log::info!(
            "read the item at ({x}, {y}) as it was before the click: it will be read once more"
        );
    }

    if !effects.changed {
        return effects;
    }

    let judged = snapshot
        .advice
        .as_ref()
        .map(|advice| (&advice.item_name, advice.item_level, advice.verdict, advice.out_of_reach));

    log::info!(
        "read an item at ({x}, {y}): last judged (name, item level, verdict, out of reach) \
         {judged:?}, lock {:?}, notice {:?}",
        snapshot.lock,
        snapshot.notice,
    );

    let unreadable = snapshot
        .advice
        .filter(|advice| advice.verdict == Verdict::Unreadable)
        .and_then(|advice| advice.obstacle);

    if let Some(obstacle) = unreadable {
        // The item text is the one thing needed to work out why.
        log::warn!("could not read an item ({obstacle:?}):\n{text}");
    }

    effects
}

/// Works out whether the game is in the foreground and moves the overlay onto it.
fn track_game_window(runtime: &Runtime, overlay: OverlayWindow) {
    let config = runtime.config();
    let game: Option<Rect> = foreground_window()
        .filter(|window| window.title == config.settings.game_window_title)
        .map(|window| window.client);

    {
        let mut session = runtime.session();
        session.set_game_focused(game.is_some());
        if let Some(game) = game {
            session.set_game_height(game.height);
        }
    }

    match game {
        Some(game) => overlay.show_at(overlay_rect(game, config.settings.overlay)),
        None => overlay.hide(),
    }
}

fn publish(runtime: &Runtime, app: &AppHandle) {
    emit(app, SNAPSHOT_EVENT, &runtime.snapshot());
}

fn emit<T: serde::Serialize + Clone>(app: &AppHandle, event: &str, payload: &T) {
    if let Err(error) = app.emit(event, payload) {
        log::warn!("could not send `{event}` to the windows: {error}");
    }
}
