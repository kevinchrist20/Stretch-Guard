use crate::models::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{watch, Mutex};

/// What the timer loop is currently counting. The loop transitions
/// between the two phases and every command either mutates the phase
/// or flags the loop to do so — there is exactly one code path for
/// entering a break, so the UI and the engine can't drift apart.
#[derive(Debug, Clone, Copy)]
pub enum Phase {
    /// Counting down to the next break; `elapsed_secs` ticks up.
    Working { elapsed_secs: u64 },
    /// Break in progress; `remaining_secs` ticks down.
    OnBreak { remaining_secs: u64 },
}

pub struct TimerState {
    settings: Mutex<AppSettings>,
    phase: Mutex<Phase>,
    running: AtomicBool,
    /// Set from the UI/tray to jump into a break on the next tick.
    force_break: AtomicBool,
    cancel_token: Mutex<Option<watch::Sender<bool>>>,
}

impl TimerState {
    #[allow(dead_code)] // kept as the default constructor for tests
    pub fn new() -> Self {
        Self::with_settings(AppSettings::default())
    }

    pub fn with_settings(settings: AppSettings) -> Self {
        Self {
            settings: Mutex::new(settings),
            phase: Mutex::new(Phase::Working { elapsed_secs: 0 }),
            running: AtomicBool::new(false),
            force_break: AtomicBool::new(false),
            cancel_token: Mutex::new(None),
        }
    }

    pub async fn settings(&self) -> AppSettings {
        self.settings.lock().await.clone()
    }

    pub async fn phase(&self) -> Phase {
        *self.phase.lock().await
    }

    async fn set_phase(&self, phase: Phase) {
        *self.phase.lock().await = phase;
    }

    /// Applies new settings with clamping to the documented UI ranges.
    pub async fn update_settings(&self, settings: AppSettings) {
        let mut current = self.settings.lock().await;
        current.interval_minutes = settings.interval_minutes.clamp(15, 180);
        current.break_minutes = settings.break_minutes.clamp(5, 30);
        current.camera_enabled = settings.camera_enabled;
    }

    pub async fn status(&self) -> TimerStatus {
        TimerStatus {
            is_running: self.running.load(Ordering::SeqCst),
            is_on_break: matches!(self.phase().await, Phase::OnBreak { .. }),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

const STRETCH_SUGGESTIONS: &[&str] = &[
    "Stand up and do 10 neck rolls — 5 each direction",
    "Walk to the kitchen and drink a glass of water 💧",
    "Do 15 standing shoulder shrugs, hold at top for 3 seconds",
    "Touch your toes, hold for 20 seconds, repeat 3 times",
    "Do the 20-20-20 eye rule: look 20ft away for 20 seconds 👀",
    "Take a short walk around your space or step outside 🚶",
    "Do 10 standing torso twists, slow and controlled",
    "Stretch your wrists: extend arm, pull fingers back, 15s each hand",
    "Do 5 deep breaths: in for 4s, hold 4s, out for 6s 🧘",
    "Stand and do 10 calf raises, hold at the top each time",
];

fn random_suggestion() -> String {
    let idx = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos() as usize
        % STRETCH_SUGGESTIONS.len();
    STRETCH_SUGGESTIONS[idx].to_string()
}

fn show_break_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("break") {
        window.show().ok();
        window.set_fullscreen(true).ok();
        window.set_focus().ok();
    }
}

fn hide_break_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("break") {
        window.hide().ok();
    }
}

/// Starts the timer loop. Idempotent: a second call while the loop is
/// running is a no-op, so the UI and the tray can both call it freely.
pub async fn start_timer(app: AppHandle, state: Arc<TimerState>) {
    // Swap instead of load: guarantees a second caller can never spawn
    // a duplicate loop between the check and the spawn.
    if state.running.swap(true, Ordering::SeqCst) {
        return;
    }

    let (cancel_tx, cancel_rx) = watch::channel(false);
    *state.cancel_token.lock().await = Some(cancel_tx);

    app.emit("timer-state-changed", state.status().await).ok();

    tokio::spawn(run_loop(app, state, cancel_rx));
}

/// One loop owns the whole lifecycle. Each tick reads the current phase
/// and advances it by one second — Working ticks up toward the break,
/// OnBreak ticks down toward `break-ended`.
async fn run_loop(app: AppHandle, state: Arc<TimerState>, cancel_rx: watch::Receiver<bool>) {
    let mut ticker = tokio::time::interval(Duration::from_secs(1));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        ticker.tick().await;
        if *cancel_rx.borrow() {
            break;
        }

        let settings = state.settings().await;
        let break_secs = (settings.break_minutes as u64) * 60;

        match state.phase().await {
            Phase::Working { elapsed_secs } => {
                // Manual break requested from the UI or tray.
                if state.force_break.swap(false, Ordering::SeqCst) {
                    begin_break(&app, &state, break_secs).await;
                    continue;
                }

                let interval_secs = (settings.interval_minutes as u64) * 60;
                let remaining = interval_secs.saturating_sub(elapsed_secs);

                if remaining == 0 {
                    // Break boundary: hold here while a meeting is active
                    // and fire the break as soon as the meeting ends.
                    let in_meeting = crate::system::is_in_meeting();
                    app.emit("meeting-status", MeetingStatus { in_meeting }).ok();
                    if !in_meeting {
                        begin_break(&app, &state, break_secs).await;
                    }
                } else {
                    // Badge update while still counting down.
                    if elapsed_secs % 30 == 0 {
                        let in_meeting = crate::system::is_in_meeting();
                        app.emit("meeting-status", MeetingStatus { in_meeting }).ok();
                    }
                    app.emit("timer-tick", TimerTick { next_break_secs: remaining })
                        .ok();
                    state
                        .set_phase(Phase::Working {
                            elapsed_secs: elapsed_secs + 1,
                        })
                        .await;
                }
            }
            Phase::OnBreak { remaining_secs } => {
                if remaining_secs == 0 {
                    state.set_phase(Phase::Working { elapsed_secs: 0 }).await;
                    app.emit("break-ended", ()).ok();
                    hide_break_window(&app);
                } else {
                    app.emit(
                        "break-tick",
                        serde_json::json!({ "remaining_secs": remaining_secs }),
                    )
                    .ok();
                    state
                        .set_phase(Phase::OnBreak {
                            remaining_secs: remaining_secs - 1,
                        })
                        .await;
                }
            }
        }
    }

    state.running.store(false, Ordering::SeqCst);
}

/// The single transition into a break — emits `break-started` and shows
/// the window. Both natural expiry and manual trigger come through here.
async fn begin_break(app: &AppHandle, state: &Arc<TimerState>, break_secs: u64) {
    state
        .set_phase(Phase::OnBreak {
            remaining_secs: break_secs,
        })
        .await;
    app.emit(
        "break-started",
        BreakEvent {
            duration_secs: break_secs,
            suggestion: random_suggestion(),
        },
    )
    .ok();
    show_break_window(app);
}

pub async fn stop_timer(app: AppHandle, state: Arc<TimerState>) {
    if let Some(cancel_tx) = state.cancel_token.lock().await.take() {
        cancel_tx.send(true).ok();
    }
    state.force_break.store(false, Ordering::SeqCst);

    let was_on_break = matches!(state.phase().await, Phase::OnBreak { .. });
    state.set_phase(Phase::Working { elapsed_secs: 0 }).await;

    if state.running.swap(false, Ordering::SeqCst) {
        app.emit("timer-state-changed", state.status().await).ok();
    }
    if was_on_break {
        // The loop is gone, so the UI would never hear the break ended.
        app.emit("break-ended", ()).ok();
        hide_break_window(&app);
    }
}

/// Jump straight into a break, whether or not the timer is running.
/// If a break is already in progress, restarts its countdown.
pub async fn force_break(app: AppHandle, state: Arc<TimerState>) {
    if let Phase::OnBreak { .. } = state.phase().await {
        let break_secs = (state.settings().await.break_minutes as u64) * 60;
        begin_break(&app, &state, break_secs).await;
        return;
    }

    state.force_break.store(true, Ordering::SeqCst);
    if !state.is_running() {
        start_timer(app, state).await;
    }
}

/// Skip the current break. The work interval restarts from zero,
/// matching the pre-existing behaviour of an early dismissal.
pub async fn dismiss_break(app: AppHandle, state: Arc<TimerState>) {
    {
        let mut phase = state.phase.lock().await;
        if matches!(*phase, Phase::OnBreak { .. }) {
            *phase = Phase::Working { elapsed_secs: 0 };
        }
    }
    app.emit("break-ended", ()).ok();
    hide_break_window(&app);
}
