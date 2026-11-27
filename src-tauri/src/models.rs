use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub interval_minutes: u32,
    pub break_minutes: u32,
    pub camera_enabled: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            interval_minutes: 60,
            break_minutes: 10,
            camera_enabled: false,
        }
    }
}

/// Live engine state. Kept separate from `AppSettings` — the running
/// state changes constantly, settings change rarely and are persisted.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TimerStatus {
    pub is_running: bool,
    pub is_paused: bool,
    pub is_on_break: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakEvent {
    pub duration_secs: u64,
    pub suggestion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerTick {
    pub next_break_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingStatus {
    pub in_meeting: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoseUpdate {
    pub status: String, // "sitting", "standing", "moving"
}
