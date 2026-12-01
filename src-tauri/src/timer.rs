use crate::models::*;
use crate::tray;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{watch, Mutex};

/// How long the engine will wait past countdown zero for the frontend
/// to confirm the pose condition. Backstop so a stuck frontend (or a
/// user with a dead camera feed) can never be trapped indefinitely —
/// Escape still works before this, but this bound holds even if the
/// webview is completely unresponsive.
const HOLD_MAX_SECS: u64 = 300;

/// What the timer loop is currently counting. The loop transitions
/// between the two phases and every command either mutates the phase
/// or flags the loop to do so — there is exactly one code path for
/// entering a break, so the UI and the engine can't drift apart.
#[derive(Debug, Clone, Copy)]
pub enum Phase {
    /// Counting down to the next break; `elapsed_secs` ticks up.
    Working { elapsed_secs: u64 },
    /// Break in progress; `remaining_secs` ticks down. Reaching 0 with
    /// the camera enabled holds here until the frontend confirms the
    /// user met the pose condition (`complete_break`).
    OnBreak { remaining_secs: u64 },
}

pub struct TimerState {
    settings: Mutex<AppSettings>,
    phase: Mutex<Phase>,
    running: AtomicBool,
    /// Running but holding the countdown; elapsed time is preserved.
    paused: AtomicBool,
    /// Set from the UI/tray to jump into a break on the next tick.
    force_break: AtomicBool,
    cancel_token: Mutex<Option<watch::Sender<bool>>>,
    /// When the OnBreak countdown hit zero with the camera on — marks
    /// the start of the pose-verification hold.
    hold_since: Mutex<Option<Instant>>,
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
            paused: AtomicBool::new(false),
            force_break: AtomicBool::new(false),
            cancel_token: Mutex::new(None),
            hold_since: Mutex::new(None),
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

    /// Seconds until the next break in the current phase, or None on break.
    async fn working_remaining(&self) -> Option<u64> {
        match self.phase().await {
            Phase::Working { elapsed_secs } => {
                let interval_secs = (self.settings().await.interval_minutes as u64) * 60;
                Some(interval_secs.saturating_sub(elapsed_secs))
            }
            Phase::OnBreak { .. } => None,
        }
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
            is_paused: self.paused.load(Ordering::SeqCst),
            is_on_break: matches!(self.phase().await, Phase::OnBreak { .. }),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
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
        // Cover the monitor even if the fullscreen toggle misbehaves on
        // a borderless window: pin the window to the monitor's bounds
        // while hidden (no flicker), then ask for real fullscreen too.
        let monitor = window
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| app.primary_monitor().ok().flatten());
        if let Some(monitor) = monitor {
            window
                .set_position(tauri::PhysicalPosition::new(
                    monitor.position().x,
                    monitor.position().y,
                ))
                .ok();
            window
                .set_size(tauri::PhysicalSize::new(
                    monitor.size().width,
                    monitor.size().height,
                ))
                .ok();
        }
        window.show().ok();
        window.set_fullscreen(true).ok();
        window.set_always_on_top(true).ok();
        window.set_focus().ok();
    }
}

fn hide_break_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("break") {
        // Leave fullscreen so the next break starts from a clean state.
        window.set_fullscreen(false).ok();
        window.hide().ok();
    }
}

fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        window.hide().ok();
    }
}

/// The single transition into a break — arms the input guard, hides the
/// settings window and shows the fullscreen overlay. Both natural
/// expiry and manual triggers come through here.
async fn begin_break(app: &AppHandle, state: &Arc<TimerState>, break_secs: u64) {
    state
        .set_phase(Phase::OnBreak {
            remaining_secs: break_secs,
        })
        .await;
    *state.hold_since.lock().await = None;

    crate::input_guard::enable(app);
    hide_main_window(app);
    app.emit(
        "break-started",
        BreakEvent {
            duration_secs: break_secs,
            suggestion: random_suggestion(),
        },
    )
    .ok();
    show_break_window(app);

    tray::update_countdown(app, &format!("break · {}", tray::fmt_duration(break_secs)));
    tray::update_pause_label(app, state.status().await);
}

/// The single transition out of a break — releases the input guard,
/// restarts the work interval and hides the break window. The main
/// window stays hidden; the user reopens it from the tray.
async fn end_break(app: &AppHandle, state: &Arc<TimerState>) {
    crate::input_guard::disable();
    state.set_phase(Phase::Working { elapsed_secs: 0 }).await;
    *state.hold_since.lock().await = None;
    app.emit("break-ended", ()).ok();
    hide_break_window(app);

    let remaining = state.working_remaining().await.unwrap_or(0);
    tray::update_countdown(
        app,
        &format!("next break in {}", tray::fmt_duration(remaining)),
    );
    tray::update_pause_label(app, state.status().await);
}

/// Starts the timer loop. Idempotent: a second call while the loop is
/// running is a no-op, so the UI and the tray can both call it freely.
pub async fn start_timer(app: AppHandle, state: Arc<TimerState>) {
    // Swap instead of load: guarantees a second caller can never spawn
    // a duplicate loop between the check and the spawn.
    if state.running.swap(true, Ordering::SeqCst) {
        return;
    }
    state.paused.store(false, Ordering::SeqCst);

    let (cancel_tx, cancel_rx) = watch::channel(false);
    *state.cancel_token.lock().await = Some(cancel_tx);

    let status = state.status().await;
    app.emit("timer-state-changed", status).ok();
    tray::update_pause_label(&app, status);
    let interval_secs = (state.settings().await.interval_minutes as u64) * 60;
    tray::update_countdown(
        &app,
        &format!("next break in {}", tray::fmt_duration(interval_secs)),
    );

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
                // Manual break requested from the UI or tray — honoured
                // even while paused, so "take a break now" always works.
                if state.force_break.swap(false, Ordering::SeqCst) {
                    begin_break(&app, &state, break_secs).await;
                    continue;
                }

                let interval_secs = (settings.interval_minutes as u64) * 60;
                let remaining = interval_secs.saturating_sub(elapsed_secs);

                if state.paused.load(Ordering::SeqCst) {
                    // Frozen countdown; elapsed time is preserved.
                    app.emit("timer-tick", TimerTick { next_break_secs: remaining })
                        .ok();
                    tray::update_countdown(
                        &app,
                        &format!("paused · {}", tray::fmt_duration(remaining)),
                    );
                    continue;
                }

                if remaining == 0 {
                    // Break boundary: hold here while a meeting is active
                    // and fire the break as soon as the meeting ends.
                    let in_meeting = crate::system::is_in_meeting();
                    app.emit("meeting-status", MeetingStatus { in_meeting }).ok();
                    if in_meeting {
                        // Keep the UI and tray in sync while holding —
                        // without a tick the frontend freezes on the last
                        // emitted second (00:01) and the hold looks like
                        // the timer is broken.
                        app.emit("timer-tick", TimerTick { next_break_secs: 0 })
                            .ok();
                        tray::update_countdown(&app, "meeting · break on hold");
                    } else {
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
                    tray::update_countdown(
                        &app,
                        &format!("next break in {}", tray::fmt_duration(remaining)),
                    );
                    state
                        .set_phase(Phase::Working {
                            elapsed_secs: elapsed_secs + 1,
                        })
                        .await;
                }
            }
            Phase::OnBreak { remaining_secs } => {
                if remaining_secs == 0 {
                    // Countdown reached zero. With the camera enabled the
                    // frontend verifies the pose condition (standing or
                    // moving) and calls `complete_break`; hold until then,
                    // bounded by HOLD_MAX_SECS.
                    if settings.camera_enabled {
                        let mut hold_since = state.hold_since.lock().await;
                        let since = *hold_since.get_or_insert_with(Instant::now);
                        if since.elapsed() < Duration::from_secs(HOLD_MAX_SECS) {
                            app.emit(
                                "break-tick",
                                serde_json::json!({ "remaining_secs": 0 }),
                            )
                            .ok();
                            tray::update_countdown(&app, "break · stand up to finish");
                            continue;
                        }
                    }
                    end_break(&app, &state).await;
                } else {
                    app.emit(
                        "break-tick",
                        serde_json::json!({ "remaining_secs": remaining_secs }),
                    )
                    .ok();
                    tray::update_countdown(
                        &app,
                        &format!("break · {}", tray::fmt_duration(remaining_secs)),
                    );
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

/// Halts the countdown while keeping the elapsed work time. The tray
/// item flips to "Resume"; a no-op when nothing is running or a break
/// is in progress — breaks are never pausable.
pub async fn pause_timer(app: AppHandle, state: Arc<TimerState>) {
    if !state.is_running() {
        return;
    }
    if matches!(state.phase().await, Phase::OnBreak { .. }) {
        return;
    }
    state.paused.store(true, Ordering::SeqCst);

    let status = state.status().await;
    app.emit("timer-state-changed", status).ok();
    tray::update_pause_label(&app, status);
    let remaining = state.working_remaining().await.unwrap_or(0);
    tray::update_countdown(&app, &format!("paused · {}", tray::fmt_duration(remaining)));
}

pub async fn resume_timer(app: AppHandle, state: Arc<TimerState>) {
    if !state.is_paused() {
        return;
    }
    state.paused.store(false, Ordering::SeqCst);

    let status = state.status().await;
    app.emit("timer-state-changed", status).ok();
    tray::update_pause_label(&app, status);
    let remaining = state.working_remaining().await.unwrap_or(0);
    tray::update_countdown(
        &app,
        &format!("next break in {}", tray::fmt_duration(remaining)),
    );
}

pub async fn stop_timer(app: AppHandle, state: Arc<TimerState>) {
    if let Some(cancel_tx) = state.cancel_token.lock().await.take() {
        cancel_tx.send(true).ok();
    }
    state.force_break.store(false, Ordering::SeqCst);

    let was_on_break = matches!(state.phase().await, Phase::OnBreak { .. });
    if was_on_break {
        end_break(&app, &state).await;
    } else {
        state.set_phase(Phase::Working { elapsed_secs: 0 }).await;
    }
    state.paused.store(false, Ordering::SeqCst);

    if state.running.swap(false, Ordering::SeqCst) || was_on_break {
        let status = state.status().await;
        app.emit("timer-state-changed", status).ok();
        tray::update_pause_label(&app, status);
    }
    tray::update_countdown(&app, "timer stopped");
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

/// Frontend confirms the break conditions were met (or the countdown
/// expired without a camera). Ends the break normally.
pub async fn complete_break(app: AppHandle, state: Arc<TimerState>) {
    if matches!(state.phase().await, Phase::OnBreak { .. }) {
        end_break(&app, &state).await;
    }
}

/// Skip the current break via Escape — the emergency exit that works
/// even with the input guard active. The work interval restarts from
/// zero, matching an early dismissal.
pub async fn dismiss_break(app: AppHandle, state: Arc<TimerState>) {
    complete_break(app, state).await;
}
