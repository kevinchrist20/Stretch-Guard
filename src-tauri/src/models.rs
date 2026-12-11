use serde::{Deserialize, Serialize};

/// What the user wants a break to protect. Drives the prompt shown in
/// the break overlay; timing and enforcement are unaffected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CareFocus {
    Movement,
    Eyes,
    Both,
}

impl Default for CareFocus {
    fn default() -> Self {
        Self::Movement
    }
}

impl CareFocus {
    /// True when the chosen focus includes the 20-20-20 eye cadence.
    pub fn includes_eyes(self) -> bool {
        matches!(self, Self::Eyes | Self::Both)
    }
}

fn default_eye_interval_minutes() -> u32 {
    20
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub interval_minutes: u32,
    pub break_minutes: u32,
    pub camera_enabled: bool,
    /// Missing in older settings stores; defaults to movement so the
    /// existing behavior is preserved until the user chooses.
    #[serde(default)]
    pub care_focus: CareFocus,
    /// How often the ambient 20-20-20 card appears when the focus
    /// includes eyes. The card itself is always 20 seconds.
    #[serde(default = "default_eye_interval_minutes")]
    pub eye_interval_minutes: u32,
    /// Allows eye-focused big breaks without the frequent ambient card.
    #[serde(default = "default_true")]
    pub eye_micro_breaks: bool,
    /// Optional soft chime when the ambient card appears.
    #[serde(default)]
    pub eye_sound: bool,
    /// False only for a genuinely fresh store
    #[serde(default)]
    pub onboarded: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            interval_minutes: 60,
            break_minutes: 10,
            camera_enabled: false,
            care_focus: CareFocus::default(),
            eye_interval_minutes: default_eye_interval_minutes(),
            eye_micro_breaks: true,
            eye_sound: false,
            onboarded: false,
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
    /// The care focus active when the break started. The overlay uses it
    /// to pick a movement, eye-rest, or mixed prompt without another IPC
    /// round trip mid-break.
    pub care_focus: CareFocus,
    pub camera_enabled: bool,
    /// Monotonic id for this break. The break window echoes it back when
    /// it asks the backend to arm the input guard, so a late ack from an
    /// old break can never lock a new one.
    pub generation: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerTick {
    pub next_break_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EyeBreakEvent {
    pub duration_secs: u64,
    pub prompt: String,
    /// Whether the user opted into the soft chime.
    pub sound: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EyeTick {
    pub remaining_secs: u64,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn care_focus_serializes_as_snake_case() {
        assert_eq!(
            serde_json::to_string(&CareFocus::Movement).unwrap(),
            "\"movement\""
        );
        assert_eq!(serde_json::to_string(&CareFocus::Eyes).unwrap(), "\"eyes\"");
        assert_eq!(serde_json::to_string(&CareFocus::Both).unwrap(), "\"both\"");
        assert_eq!(
            serde_json::from_str::<CareFocus>("\"eyes\"").unwrap(),
            CareFocus::Eyes
        );
    }

    #[test]
    fn old_settings_default_to_movement() {
        let settings: AppSettings = serde_json::from_str(
            r#"{"interval_minutes":60,"break_minutes":10,"camera_enabled":false}"#,
        )
        .unwrap();
        assert_eq!(settings.care_focus, CareFocus::Movement);
        assert_eq!(settings.eye_interval_minutes, 20);
        assert!(settings.eye_micro_breaks);
        assert!(!settings.eye_sound);
        assert!(!settings.onboarded);
    }

    #[test]
    fn eye_focus_includes_micro_breaks() {
        assert!(!CareFocus::Movement.includes_eyes());
        assert!(CareFocus::Eyes.includes_eyes());
        assert!(CareFocus::Both.includes_eyes());
    }
}
