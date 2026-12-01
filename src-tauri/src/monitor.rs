//! Background clipboard monitor.
//!
//! A single dedicated thread owns the OS clipboard and the [`ClipboardMonitor`]
//! state machine. Everything that can touch the clipboard goes through it:
//!
//! - polling reads (see [`ClipboardMonitor`] for the change-detection rules),
//! - copy-back writes issued by the UI, so the echo can be suppressed,
//! - settings reloads, so a new interval or pause takes effect immediately.
//!
//! Tauri commands only talk to this thread through [`MonitorHandle`], which is
//! `Send + Sync` and never blocks the UI for longer than one clipboard write.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use clipforge_core::{
    ClipboardMonitor, ClipboardPayload, ExclusionMatcher, MonitorEvent, Settings,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::platform::{PlatformCapabilities, ReadLimits, ReadOutcome, SystemClipboard};
use crate::state::AppState;
use crate::storage::now_ms;

/// Emitted when an entry was stored, so the open window can refresh. The payload
/// contains an entry id only - never clipboard content.
pub const HISTORY_CHANGED_EVENT: &str = "clipforge://history-changed";

/// How long a UI copy-back waits for the monitor thread before reporting failure.
const WRITE_TIMEOUT: Duration = Duration::from_secs(3);

/// Upper bound on how long the thread waits for a command while paused.
const PAUSED_TICK: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Serialize)]
pub struct MonitorStatus {
    pub running: bool,
    pub paused: bool,
    /// `None` until the clipboard has been opened (or if it could not be).
    pub capabilities: Option<PlatformCapabilities>,
    pub last_capture_at: Option<i64>,
    /// Why the last observation was not stored, e.g. `TextTooLarge`.
    pub last_skip: Option<String>,
    pub last_error: Option<String>,
}

impl MonitorStatus {
    fn initial() -> Self {
        Self {
            running: true,
            paused: false,
            capabilities: None,
            last_capture_at: None,
            last_skip: None,
            last_error: None,
        }
    }
}

#[derive(Clone, Serialize)]
struct HistoryChanged {
    entry_id: i64,
}

enum Command {
    Write {
        payload: ClipboardPayload,
        reply: Sender<Result<(), String>>,
    },
    ReloadSettings,
}

/// Cheap, cloneable handle used by Tauri commands.
#[derive(Clone)]
pub struct MonitorHandle {
    commands: Sender<Command>,
    status: Arc<Mutex<MonitorStatus>>,
}

impl MonitorHandle {
    pub fn status(&self) -> MonitorStatus {
        self.status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Writes to the clipboard on the monitor thread and waits for the result.
    pub fn write(&self, payload: ClipboardPayload) -> Result<(), String> {
        let (reply, response) = mpsc::channel();
        self.commands
            .send(Command::Write { payload, reply })
            .map_err(|_| "the clipboard monitor is not running".to_string())?;
        response
            .recv_timeout(WRITE_TIMEOUT)
            .map_err(|_| "timed out waiting for the clipboard write".to_string())?
    }

    /// Re-reads settings, exclusion rules and the poll interval.
    pub fn reload_settings(&self) {
        // A closed channel means the monitor stopped; the settings are already
        // persisted, so the next start picks them up.
        let _ = self.commands.send(Command::ReloadSettings);
    }
}

/// Starts the monitor thread. Returns a handle even if the clipboard cannot be
/// opened: the failure is reported through [`MonitorStatus`] so the UI can show
/// it instead of the app silently doing nothing.
pub fn spawn(app: AppHandle, state: Arc<AppState>) -> MonitorHandle {
    let (commands, receiver) = mpsc::channel();
    let status = Arc::new(Mutex::new(MonitorStatus::initial()));

    let thread_status = Arc::clone(&status);
    let thread_name = "clipforge-clipboard".to_string();
    let spawned = thread::Builder::new()
        .name(thread_name.clone())
        .spawn(move || run(app, state, receiver, thread_status));

    if let Err(error) = spawned {
        let mut guard = status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.running = false;
        guard.last_error = Some(format!("could not start {thread_name}: {error}"));
    }

    MonitorHandle { commands, status }
}

fn run(
    app: AppHandle,
    state: Arc<AppState>,
    commands: mpsc::Receiver<Command>,
    status: Arc<Mutex<MonitorStatus>>,
) {
    let mut clipboard = match SystemClipboard::new() {
        Ok(clipboard) => clipboard,
        Err(error) => {
            update_status(&status, |current| {
                current.running = false;
                current.last_error = Some(error.to_string());
            });
            return;
        }
    };

    let capabilities = clipboard.capabilities();
    update_status(&status, |current| current.capabilities = Some(capabilities));

    let mut monitor = load_monitor(&state, &status);
    let mut interval = poll_interval(&monitor);
    let mut last_poll = Instant::now();

    loop {
        let wait = if monitor.is_paused() {
            PAUSED_TICK
        } else {
            interval.saturating_sub(last_poll.elapsed())
        };

        match commands.recv_timeout(wait) {
            Ok(Command::Write { payload, reply }) => {
                let hash = monitor.note_self_write(&payload);
                let result = clipboard.write(&payload);
                if result.is_err() {
                    // The clipboard still holds the previous content, so the
                    // suppression entry must not swallow a future copy.
                    monitor.cancel_self_write(&hash);
                }
                let reported = result.map_err(|error| error.to_string());
                let failure = reported.as_ref().err().cloned();
                update_status(&status, |current| {
                    if let Some(message) = failure {
                        current.last_error = Some(message);
                    }
                });
                let _ = reply.send(reported);
            }
            Ok(Command::ReloadSettings) => {
                let was_paused = monitor.is_paused();
                monitor = load_monitor(&state, &status);
                interval = poll_interval(&monitor);
                if was_paused && !monitor.is_paused() {
                    // Content copied while paused must not be captured on resume.
                    let limits = ReadLimits::from_settings(monitor.settings());
                    if let Ok(ReadOutcome::Payload(payload)) = clipboard.read(limits) {
                        monitor.prime(&payload);
                    }
                }
                update_status(&status, |current| current.paused = monitor.is_paused());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        if !monitor.is_paused() && last_poll.elapsed() >= interval {
            poll_once(&app, &state, &mut clipboard, &mut monitor, &status);
            last_poll = Instant::now();
        }
    }

    update_status(&status, |current| current.running = false);
}

fn poll_once(
    app: &AppHandle,
    state: &Arc<AppState>,
    clipboard: &mut SystemClipboard,
    monitor: &mut ClipboardMonitor,
    status: &Arc<Mutex<MonitorStatus>>,
) {
    let limits = ReadLimits::from_settings(monitor.settings());
    match clipboard.read(limits) {
        Ok(ReadOutcome::Empty) => {}
        Ok(ReadOutcome::TooLarge {
            kind,
            size_bytes,
            limit_bytes,
        }) => {
            let summary = format!(
                "{} payload of {size_bytes} B exceeds the {limit_bytes} B limit",
                kind.as_str()
            );
            update_status(status, |current| current.last_skip = Some(summary));
        }
        Ok(ReadOutcome::Payload(payload)) => {
            let source = clipboard.foreground_application().unwrap_or_default();
            let now = now_ms();
            match state.with_db(|db| monitor.observe(db, payload, source, now)) {
                Ok(event) if event.is_capture() => {
                    let entry_id = match event {
                        MonitorEvent::Captured { entry_id }
                        | MonitorEvent::Promoted { entry_id } => entry_id,
                        _ => unreachable!("is_capture only matches capture events"),
                    };
                    update_status(status, |current| {
                        current.last_capture_at = Some(now);
                        current.last_skip = None;
                        current.last_error = None;
                    });
                    if let Err(error) = app.emit(HISTORY_CHANGED_EVENT, HistoryChanged { entry_id })
                    {
                        // Emitting only fails when there is no window; the entry
                        // is already stored, so this is not an error condition.
                        tracing::debug!(%error, "could not notify the window");
                    }
                }
                Ok(MonitorEvent::Skipped(reason)) => {
                    update_status(status, |current| {
                        current.last_skip = Some(format!("{reason:?}"));
                    });
                }
                Ok(_) => {}
                Err(error) => {
                    update_status(status, |current| {
                        current.last_error = Some(error.to_string())
                    });
                }
            }
        }
        Err(error) => {
            update_status(status, |current| {
                current.last_error = Some(error.to_string())
            });
        }
    }
}

fn load_monitor(state: &Arc<AppState>, status: &Arc<Mutex<MonitorStatus>>) -> ClipboardMonitor {
    match state.with_db(|db| {
        let settings = db.load_settings()?;
        let exclusions = ExclusionMatcher::new(db.list_excluded_apps()?);
        Ok((settings, exclusions))
    }) {
        Ok((settings, exclusions)) => {
            update_status(status, |current| {
                current.paused = !settings.monitoring_enabled;
                current.last_error = None;
            });
            ClipboardMonitor::new(settings, exclusions)
        }
        Err(error) => {
            // Fall back to defaults rather than stopping monitoring entirely;
            // the failure is visible in the status.
            update_status(status, |current| {
                current.last_error = Some(error.to_string())
            });
            ClipboardMonitor::new(Settings::default(), ExclusionMatcher::default())
        }
    }
}

fn poll_interval(monitor: &ClipboardMonitor) -> Duration {
    Duration::from_millis(monitor.settings().poll_interval_ms)
}

fn update_status(status: &Arc<Mutex<MonitorStatus>>, mutate: impl FnOnce(&mut MonitorStatus)) {
    let mut guard = status
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    mutate(&mut guard);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_to_a_stopped_monitor_reports_failure_instead_of_panicking() {
        let (commands, receiver) = mpsc::channel();
        drop(receiver);
        let handle = MonitorHandle {
            commands,
            status: Arc::new(Mutex::new(MonitorStatus::initial())),
        };
        let error = handle
            .write(ClipboardPayload::Text {
                text: "hello".into(),
            })
            .unwrap_err();
        assert!(error.contains("not running"), "{error}");
    }

    #[test]
    fn status_reports_the_initial_state() {
        let (commands, _receiver) = mpsc::channel();
        let handle = MonitorHandle {
            commands,
            status: Arc::new(Mutex::new(MonitorStatus::initial())),
        };
        let status = handle.status();
        assert!(status.running);
        assert!(!status.paused);
        assert!(status.capabilities.is_none());
        assert!(status.last_error.is_none());
    }

    #[test]
    fn status_keys_match_the_typescript_type() {
        let status = MonitorStatus {
            running: true,
            paused: false,
            capabilities: Some(PlatformCapabilities {
                background_monitoring: true,
                source_attribution: false,
                notes: "note",
            }),
            last_capture_at: Some(5),
            last_skip: Some("TextTooLarge".into()),
            last_error: None,
        };
        let value = serde_json::to_value(&status).unwrap();
        for key in [
            "running",
            "paused",
            "capabilities",
            "last_capture_at",
            "last_skip",
            "last_error",
        ] {
            assert!(value.get(key).is_some(), "missing key {key}");
        }
        for key in ["background_monitoring", "source_attribution", "notes"] {
            assert!(value["capabilities"].get(key).is_some(), "missing {key}");
        }
    }
}
