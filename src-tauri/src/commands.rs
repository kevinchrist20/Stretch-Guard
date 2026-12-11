use crate::eye_timer;
use crate::input_guard;
use crate::models::{AppSettings, TimerStatus};
use crate::timer;
use crate::utils::save_settings;
use std::sync::Arc;
use tauri::AppHandle;

#[tauri::command]
pub async fn get_settings(
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<AppSettings, String> {
    Ok(state.settings().await)
}

#[tauri::command]
pub async fn get_status(
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<TimerStatus, String> {
    Ok(state.status().await)
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    settings: AppSettings,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    state.update_settings(settings).await;
    save_settings(&app, &state.settings().await)
}

#[tauri::command]
pub async fn start_timer(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::start_timer(app, Arc::clone(&state)).await;
    Ok(())
}

#[tauri::command]
pub async fn pause_timer(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::pause_timer(app, Arc::clone(&state)).await;
    Ok(())
}

#[tauri::command]
pub async fn resume_timer(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::resume_timer(app, Arc::clone(&state)).await;
    Ok(())
}

#[tauri::command]
pub async fn stop_timer(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::stop_timer(app, Arc::clone(&state)).await;
    Ok(())
}

#[tauri::command]
pub async fn trigger_break_now(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::force_break(app, Arc::clone(&state)).await;
    Ok(())
}

/// Frontend confirms the break condition was met — the camera saw the
/// user standing or moving.
#[tauri::command]
pub async fn complete_break(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::complete_break(app, Arc::clone(&state)).await;
    Ok(())
}

/// Arms the input guard for a camera-enabled break. The break overlay
/// only calls this once the camera is running or has definitively
/// failed, so a macOS permission prompt can never appear behind locked
/// input.
#[tauri::command]
pub async fn arm_break_guard(
    app: AppHandle,
    generation: u64,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::arm_break_guard(app, Arc::clone(&state), generation).await;
    Ok(())
}

#[tauri::command]
pub async fn dismiss_break(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::dismiss_break(app, Arc::clone(&state)).await;
    Ok(())
}

/// Whether the input guard can actually block input (tap installed),
/// so the break overlay can show accurate enforcement status.
#[tauri::command]
pub async fn get_input_guard_status() -> Result<input_guard::GuardStatus, String> {
    Ok(input_guard::status())
}

/// Opens the macOS Accessibility settings pane, where the permission
/// for blocking input during breaks is granted.
#[tauri::command]
pub async fn open_accessibility_settings() -> Result<(), String> {
    input_guard::open_permission_settings();
    Ok(())
}

/// Opens the macOS camera privacy pane. The settings window calls this
/// when camera access has been denied.
#[tauri::command]
pub fn open_camera_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Camera")
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Dismisses the ambient eye card. The card is never enforced, so this
/// simply hides it and lets the eye timer reset.
#[tauri::command]
pub fn dismiss_eye_break(app: AppHandle) -> Result<(), String> {
    eye_timer::dismiss_active(&app);
    Ok(())
}

/// Shows the eye card once from Settings, even while the timer is
/// stopped, so the user can see what the 20-second cue looks like.
#[tauri::command]
pub fn preview_eye_break(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    eye_timer::preview(app, Arc::clone(&state));
    Ok(())
}
