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

/// Frontend confirms the break conditions were met (time elapsed and,
/// with the camera on, the user is standing or moving).
#[tauri::command]
pub async fn complete_break(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::complete_break(app, Arc::clone(&state)).await;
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
