use crate::models::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

pub struct TimerState {
    pub settings: Mutex<AppSettings>,
    pub running: AtomicBool,
    pub on_break: AtomicBool,
    cancel_token: Mutex<Option<tokio::sync::watch::Sender<bool>>>,
}

impl TimerState {
    pub fn new() -> Self {
        Self {
            settings: Mutex::new(AppSettings::default()),
            running: AtomicBool::new(false),
            on_break: AtomicBool::new(false),
            cancel_token: Mutex::new(None),
        }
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

pub async fn start_timer(app: AppHandle, state: Arc<TimerState>) {
    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);

    {
        let mut token = state.cancel_token.lock().await;
        *token = Some(cancel_tx);
    }

    state.running.store(true, Ordering::SeqCst);

    let settings = state.settings.lock().await.clone();
    let interval_secs = (settings.interval_minutes as u64) * 60;
    let break_secs = (settings.break_minutes as u64) * 60;

    tokio::spawn(async move {
        let mut elapsed: u64 = 0;

        loop {
            // Check cancellation
            if *cancel_rx.borrow() {
                break;
            }

            // Work countdown
            let remaining = interval_secs.saturating_sub(elapsed);

            // Emit tick to frontend
            app.emit("timer-tick", TimerTick { next_break_secs: remaining }).ok();

            // Check for meeting every 30 seconds
            if elapsed % 30 == 0 {
                let in_meeting = crate::system::is_in_meeting();
                app.emit("meeting-status", MeetingStatus { in_meeting }).ok();

                if in_meeting && remaining == 0 {
                    // Meeting active — postpone break, reset timer
                    elapsed = 0;
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            }

            if remaining == 0 {
                // Time for a break!
                state.on_break.store(true, Ordering::SeqCst);

                let suggestion = random_suggestion();
                app.emit(
                    "break-started",
                    BreakEvent {
                        duration_secs: break_secs,
                        suggestion,
                    },
                )
                .ok();

                // Show the window for the break
                if let Some(window) = app.get_webview_window("main") {
                    window.show().ok();
                    window.set_focus().ok();
                }

                // Optional: lock the screen
                // crate::system::lock_screen();

                // Break countdown
                for i in (0..break_secs).rev() {
                    if *cancel_rx.borrow() || !state.on_break.load(Ordering::SeqCst) {
                        break;
                    }

                    app.emit("break-tick", serde_json::json!({ "remaining_secs": i })).ok();
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }

                state.on_break.store(false, Ordering::SeqCst);
                app.emit("break-ended", ()).ok();
                elapsed = 0;
            } else {
                tokio::time::sleep(Duration::from_secs(1)).await;
                elapsed += 1;
            }
        }

        state.running.store(false, Ordering::SeqCst);
    });
}

pub async fn stop_timer(state: Arc<TimerState>) {
    if let Some(cancel_tx) = state.cancel_token.lock().await.take() {
        cancel_tx.send(true).ok();
    }
    state.running.store(false, Ordering::SeqCst);
    state.on_break.store(false, Ordering::SeqCst);
}
