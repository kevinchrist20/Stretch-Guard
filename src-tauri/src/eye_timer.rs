//! Ambient 20-20-20 eye breaks.
//!
//! This loop is independent of the stretch timer. It only decides when
//! a short, non-blocking eye card is due; it never touches the input
//! guard, the camera, or the main break phase. Suppression checks happen
//! when an interval elapses, so a skipped eye break is reset rather than
//! queued.

use crate::models::{EyeBreakEvent, EyeTick};
use crate::timer::{Phase, TimerState};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// The 20-20-20 rule: 20 seconds of looking away.
const EYE_BREAK_SECS: u64 = 20;
/// If a stretch break is this close, let it serve as the eye break.
const MERGE_WINDOW_SECS: u64 = 120;

/// At most one card can be visible at a time (scheduled or preview).
static CARD_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Incremented by "later" and by the main timer. A card captures this at
/// start and bails if it changes, so a dismissal that lands while the
/// card is spinning up can't be overwritten.
static DISMISS_EPOCH: AtomicU64 = AtomicU64::new(0);

const EYE_PROMPTS: &[&str] = &[
    "look at something 20 ft away",
    "cover your eyes with warm palms",
    "blink slowly and fully",
    "find the furthest thing you can see",
    "let your eyes unfocus",
    "take 3 slow breaths with your eyes closed",
];

fn random_prompt() -> &'static str {
    let idx = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos() as usize
        % EYE_PROMPTS.len();
    EYE_PROMPTS[idx]
}

fn show_eye_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("eye") {
        // Prefer the monitor the cursor is on, so the card appears where
        // the user is actually working; fall back to the primary display.
        let monitor = app
            .cursor_position()
            .ok()
            .and_then(|cursor| {
                app.available_monitors().ok().and_then(|monitors| {
                    monitors.into_iter().find(|monitor| {
                        let pos = monitor.position();
                        let size = monitor.size();
                        cursor.x >= pos.x as f64
                            && cursor.x < (pos.x + size.width as i32) as f64
                            && cursor.y >= pos.y as f64
                            && cursor.y < (pos.y + size.height as i32) as f64
                    })
                })
            })
            .or_else(|| app.primary_monitor().ok().flatten());

        if let Some(monitor) = monitor {
            let scale = monitor.scale_factor();
            let margin = (24.0 * scale) as i32;
            // A hidden window normally reports its configured size; fall
            // back to the config width (380 logical) if it does not.
            let width = window.outer_size().map(|size| size.width).unwrap_or(0);
            let width = if width == 0 {
                (380.0 * scale) as i32
            } else {
                width as i32
            };
            let area = monitor.work_area();
            let x = area.position.x + area.size.width as i32 - width - margin;
            let y = area.position.y + margin;
            window
                .set_position(tauri::PhysicalPosition::new(x, y))
                .ok();
        }
        window.set_always_on_top(true).ok();
        // A 20-second card is pointless if it lives on another Space.
        #[cfg(target_os = "macos")]
        window.set_visible_on_all_workspaces(true).ok();
        window.show().ok();
    }
}

fn hide_eye_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("eye") {
        window.hide().ok();
    }
}

/// Runs one 20-second card. `timer` is Some for the scheduled cadence
/// (so a stretch break or pause can cancel it) and None for a Settings
/// preview. `sound` mirrors the user's optional chime setting.
async fn run_card(
    app: &AppHandle,
    prompt: &str,
    timer: Option<&Arc<TimerState>>,
    sound: bool,
) {
    let epoch = DISMISS_EPOCH.load(Ordering::SeqCst);
    if CARD_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }

    // A dismiss that landed while this card was spinning up wins.
    if DISMISS_EPOCH.load(Ordering::SeqCst) != epoch {
        CARD_ACTIVE.store(false, Ordering::SeqCst);
        return;
    }

    // Never start a card if the main timer already moved on.
    if let Some(state) = timer {
        if !state.is_running()
            || state.is_paused()
            || matches!(state.phase().await, Phase::OnBreak { .. })
        {
            CARD_ACTIVE.store(false, Ordering::SeqCst);
            return;
        }
    }

    app.emit(
        "eye-break-started",
        EyeBreakEvent {
            duration_secs: EYE_BREAK_SECS,
            prompt: prompt.to_string(),
            sound,
        },
    )
    .ok();

    // The break may have started between the state check and here.
    if DISMISS_EPOCH.load(Ordering::SeqCst) != epoch {
        app.emit("eye-break-ended", ()).ok();
        CARD_ACTIVE.store(false, Ordering::SeqCst);
        return;
    }

    show_eye_window(app);

    let mut remaining = EYE_BREAK_SECS;
    loop {
        if DISMISS_EPOCH.load(Ordering::SeqCst) != epoch {
            break;
        }
        if let Some(state) = timer {
            if !state.is_running()
                || state.is_paused()
                || matches!(state.phase().await, Phase::OnBreak { .. })
            {
                break;
            }
        }
        app.emit(
            "eye-break-tick",
            EyeTick {
                remaining_secs: remaining,
            },
        )
        .ok();
        if remaining == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        remaining -= 1;
    }

    app.emit("eye-break-ended", ()).ok();
    hide_eye_window(app);
    CARD_ACTIVE.store(false, Ordering::SeqCst);
}

/// Hides any visible card and lets the running card unwind.
pub fn dismiss_active(app: &AppHandle) {
    DISMISS_EPOCH.fetch_add(1, Ordering::SeqCst);
    hide_eye_window(app);
}

/// Preview the card from Settings, even while the timer is stopped.
pub fn preview(app: AppHandle, state: Arc<TimerState>) {
    tauri::async_runtime::spawn(async move {
        let sound = state.settings().await.eye_sound;
        run_card(&app, random_prompt(), None, sound).await;
    });
}

/// The ambient eye loop, started once at app setup. It idles while the
/// stretch timer is stopped and resets its countdown on pause, break,
/// meeting, or a care focus that doesn't include eyes.
pub async fn run(app: AppHandle, state: Arc<TimerState>) {
    let mut ticker = tokio::time::interval(Duration::from_secs(1));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut elapsed_secs: u64 = 0;

    loop {
        ticker.tick().await;

        // Idle/reset while the stretch timer is stopped or paused.
        if !state.is_running() || state.is_paused() {
            elapsed_secs = 0;
            continue;
        }

        let settings = state.settings().await;
        if !settings.care_focus.includes_eyes() || !settings.eye_micro_breaks {
            elapsed_secs = 0;
            continue;
        }

        // A full-screen break is already the eye rest.
        if matches!(state.phase().await, Phase::OnBreak { .. }) {
            elapsed_secs = 0;
            continue;
        }

        let interval_secs = (settings.eye_interval_minutes.clamp(20, 60) as u64) * 60;
        elapsed_secs += 1;
        if elapsed_secs < interval_secs {
            continue;
        }

        // The interval elapsed. Suppress at the boundary so a skipped
        // eye break is reset, not queued.
        elapsed_secs = 0;

        if crate::system::is_in_meeting() {
            continue;
        }

        if let Some(remaining) = state.next_break_remaining_secs().await {
            if remaining <= MERGE_WINDOW_SECS {
                // The stretch break is imminent; it will serve as the
                // screen/eye rest.
                continue;
            }
        }

        let prompt = random_prompt();
        run_card(&app, prompt, Some(&state), settings.eye_sound).await;
    }
}
