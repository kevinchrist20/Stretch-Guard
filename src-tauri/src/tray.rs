//! Tray menu wiring: managed `MenuItem` handles the timer loop can
//! update from any thread, so the menu always mirrors engine state.

use crate::models::TimerStatus;
use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager, Wry};

/// The two dynamic items, kept alive here because `Menu` clones don't
/// retain a writable handle the rest of the app can reach.
pub struct TrayItems {
    pub countdown: MenuItem<Wry>,
    pub pause: MenuItem<Wry>,
}

fn with_items<R>(app: &AppHandle, f: impl FnOnce(&TrayItems) -> R) -> Option<R> {
    app.try_state::<TrayItems>().map(|items| f(&items))
}

/// Formats seconds as `m:ss` or `h:mm:ss` for an hour or more.
pub fn fmt_duration(total: u64) -> String {
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, s)
    } else {
        format!("{}:{:02}", m, s)
    }
}

pub fn update_countdown(app: &AppHandle, text: &str) {
    with_items(app, |items| items.countdown.set_text(text.to_string()).ok());
}

/// Keeps the pause item's label and clickability in sync with the
/// engine: Start Timer (stopped) / Pause (running) / Resume (paused),
/// and dead while a break is in progress (breaks aren't pausable).
pub fn update_pause_label(app: &AppHandle, status: TimerStatus) {
    let (text, enabled) = if status.is_on_break {
        ("Break in progress", false)
    } else if status.is_paused {
        ("Resume", true)
    } else if status.is_running {
        ("Pause", true)
    } else {
        ("Start Timer", true)
    };
    with_items(app, |items| {
        items.pause.set_text(text.to_string()).ok();
        items.pause.set_enabled(enabled).ok();
    });
}
