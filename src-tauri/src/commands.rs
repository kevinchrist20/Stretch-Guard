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

#[tauri::command]
pub async fn dismiss_break(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::dismiss_break(app, Arc::clone(&state)).await;
    Ok(())
}
