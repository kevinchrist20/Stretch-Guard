use crate::models::*;
use crate::tray;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{watch, Mutex};

/// The input guard may never outlive a break by more than this grace
/// period. A watchdog releases it even if the timer loop or the webview
/// gets stuck — a locked machine is never an acceptable failure mode.
const GUARD_WATCHDOG_GRACE_SECS: u64 = 30;

/// What the timer loop is currently counting. The loop transitions
/// between the two phases and every command either mutates the phase
/// or flags the loop to do so — there is exactly one code path for
/// entering a break, so the UI and the engine can't drift apart.
#[derive(Debug, Clone, Copy)]
pub enum Phase {
    /// Counting down to the next break; `elapsed_secs` ticks up.
    Working { elapsed_secs: u64 },
    /// Break in progress; `remaining_secs` ticks down. At zero the break
    /// always ends — the camera can only finish it early, never extend it.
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
    /// Monotonic id for the current break. Incremented when a break
    /// starts and when it ends, so a late camera ack or a stale watchdog
    /// from a previous break is a no-op.
    guard_epoch: AtomicU64,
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
            guard_epoch: AtomicU64::new(0),
        }
    }

    pub async fn settings(&self) -> AppSettings {
        self.settings.lock().await.clone()
    }

    pub async fn phase(&self) -> Phase {
        *self.phase.lock().await
    }

    /// Seconds until the next stretch break, or None while on a break.
    /// Used by the ambient eye timer to merge a due eye break into an
    /// imminent stretch break instead of stacking two overlays.
    pub async fn next_break_remaining_secs(&self) -> Option<u64> {
        self.working_remaining().await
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
        current.care_focus = settings.care_focus;
        current.eye_interval_minutes = settings.eye_interval_minutes.clamp(20, 60);
        current.eye_micro_breaks = settings.eye_micro_breaks;
        current.eye_sound = settings.eye_sound;
        current.onboarded = settings.onboarded;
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

/// The single transition into a break — shows the fullscreen overlay,
/// hides the settings window and, when it is safe to do so, arms the
/// input guard. Both natural expiry and manual triggers come through here.
async fn begin_break(app: &AppHandle, state: &Arc<TimerState>, break_secs: u64) {
    let settings = state.settings().await;
    // New break, new epoch: a late camera ack or a watchdog belonging to
    // a previous break can no longer touch this one.
    let generation = state.guard_epoch.fetch_add(1, Ordering::SeqCst) + 1;

    state
        .set_phase(Phase::OnBreak {
            remaining_secs: break_secs,
        })
        .await;
    // The ambient eye card must never stack with the full-screen break.
    crate::eye_timer::dismiss_active(app);

    hide_main_window(app);
    app.emit(
        "break-started",
        BreakEvent {
            duration_secs: break_secs,
            care_focus: settings.care_focus,
            camera_enabled: settings.camera_enabled,
            generation,
        },
    )
    .ok();
    show_break_window(app);

    // A camera-enabled break does not arm the input guard yet. The break
    // window must first start the camera and settle any macOS permission
    // prompt — asking for permission while the app has already swallowed
    // the user's clicks is exactly how you trap someone. The overlay
    // calls `arm_break_guard` once the camera is running or has failed;
    // if it never does, the break simply stays unenforced (fail open).
    if !settings.camera_enabled {
        crate::input_guard::enable(app);
        // The overlay is already visible and Escape may have ended the
        // break while we were arming. Never leave input swallowed for a
        // break that no longer exists.
        if state.guard_epoch.load(Ordering::SeqCst) != generation {
            crate::input_guard::disable();
        }
    }

    // Backstop: if the timer loop or the webview never ends this break,
    // release input and close the window anyway. Enforcement is allowed
    // to fail, never to outlive the break.
    let app_wd = app.clone();
    let state_wd = Arc::clone(state);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(break_secs + GUARD_WATCHDOG_GRACE_SECS)).await;
        if state_wd.guard_epoch.load(Ordering::SeqCst) == generation
            && matches!(state_wd.phase().await, Phase::OnBreak { .. })
        {
            end_break(&app_wd, &state_wd).await;
        }
    });

    tray::update_countdown(app, &format!("break · {}", tray::fmt_duration(break_secs)));
    tray::update_pause_label(app, state.status().await);
}

/// The single transition out of a break — releases the input guard,
/// restarts the work interval and hides the break window. The main
/// window stays hidden; the user reopens it from the tray.
async fn end_break(app: &AppHandle, state: &Arc<TimerState>) {
    // Invalidate any pending camera ack / watchdog before releasing.
    state.guard_epoch.fetch_add(1, Ordering::SeqCst);
    crate::input_guard::disable();
    state.set_phase(Phase::Working { elapsed_secs: 0 }).await;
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
                    // Enforcement never outlives the timer. The camera
                    // may finish the break early via `complete_break`,
                    // but it can never hold the user past zero.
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
    // A paused session shouldn't leave an ambient eye card on screen.
    crate::eye_timer::dismiss_active(&app);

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
    crate::eye_timer::dismiss_active(&app);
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

/// Called by the break overlay once the camera is running or has
/// definitively failed. Only then is it safe to swallow input: no macOS
/// permission prompt can be waiting behind the fullscreen window.
pub async fn arm_break_guard(app: AppHandle, state: Arc<TimerState>, generation: u64) {
    if state.guard_epoch.load(Ordering::SeqCst) != generation {
        return;
    }
    if !matches!(state.phase().await, Phase::OnBreak { .. }) {
        return;
    }
    // Only camera-enabled breaks defer the arm; every other path already
    // armed the guard in `begin_break`.
    if !state.settings().await.camera_enabled {
        return;
    }
    crate::input_guard::enable(&app);
    // Escape can land between the camera settling and this arm. If the
    // break is gone, undo the arm immediately — a late ack must never
    // leave the machine locked with no overlay.
    if state.guard_epoch.load(Ordering::SeqCst) != generation {
        crate::input_guard::disable();
    }
}

/// Frontend confirms the break condition was met — the camera saw the
/// user standing or moving. Ends the break early. The countdown ending
/// is handled by the timer loop, so a camera that can't see the user
/// never keeps them locked.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppSettings, CareFocus};

    #[tokio::test]
    async fn update_settings_keeps_care_focus_and_clamps_eye_interval() {
        let state = TimerState::new();
        let settings = AppSettings {
            care_focus: CareFocus::Eyes,
            eye_interval_minutes: 5,
            ..AppSettings::default()
        };

        state.update_settings(settings).await;

        let updated = state.settings().await;
        assert_eq!(updated.care_focus, CareFocus::Eyes);
        assert_eq!(updated.eye_interval_minutes, 20);
    }
}
