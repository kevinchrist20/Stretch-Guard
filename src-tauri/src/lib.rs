mod models;
mod system;
mod timer;

use models::{AppSettings, TimerStatus};
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};
use tauri_plugin_store::StoreExt;

const SETTINGS_STORE: &str = "settings.json";

fn load_settings(app: &AppHandle) -> AppSettings {
    let Ok(store) = app.store(SETTINGS_STORE) else {
        return AppSettings::default();
    };
    let num = |key: &str| store.get(key).and_then(|v| v.as_u64()).map(|v| v as u32);
    AppSettings {
        interval_minutes: num("interval_minutes").unwrap_or(60),
        break_minutes: num("break_minutes").unwrap_or(10),
        camera_enabled: store
            .get("camera_enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    }
}

fn save_settings(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let store = app.store(SETTINGS_STORE).map_err(|e| e.to_string())?;
    store.set("interval_minutes", serde_json::json!(settings.interval_minutes));
    store.set("break_minutes", serde_json::json!(settings.break_minutes));
    store.set("camera_enabled", serde_json::json!(settings.camera_enabled));
    store.save().map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_settings(
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<AppSettings, String> {
    Ok(state.settings().await)
}

#[tauri::command]
async fn get_status(state: tauri::State<'_, Arc<timer::TimerState>>) -> Result<TimerStatus, String> {
    Ok(state.status().await)
}

#[tauri::command]
async fn update_settings(
    app: AppHandle,
    settings: AppSettings,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    state.update_settings(settings).await;
    save_settings(&app, &state.settings().await)
}

#[tauri::command]
async fn start_timer(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::start_timer(app, Arc::clone(&state)).await;
    Ok(())
}

#[tauri::command]
async fn stop_timer(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::stop_timer(app, Arc::clone(&state)).await;
    Ok(())
}

#[tauri::command]
async fn trigger_break_now(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::force_break(app, Arc::clone(&state)).await;
    Ok(())
}

#[tauri::command]
async fn dismiss_break(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    timer::dismiss_break(app, Arc::clone(&state)).await;
    Ok(())
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_i = MenuItem::with_id(app, "show", "Open Stretch Guard", true, None::<&str>)?;
    let pause_i = MenuItem::with_id(app, "pause", "Pause", true, None::<&str>)?;
    let break_i = MenuItem::with_id(app, "break_now", "Take a Break Now", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_i, &pause_i, &break_i, &quit_i])?;

    let _tray = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Stretch Guard — protecting your posture")
        .on_menu_event(move |app, event| {
            match event.id.as_ref() {
                "show" => {
                    if let Some(window) = app.get_webview_window("main") {
                        window.show().ok();
                        window.set_focus().ok();
                    }
                }
                // Same code path as the UI commands, so the tray and the
                // window can never disagree about the timer state.
                "pause" => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = app.state::<Arc<timer::TimerState>>().inner().clone();
                        if state.is_running() {
                            timer::stop_timer(app.clone(), state).await;
                        } else {
                            timer::start_timer(app.clone(), state).await;
                        }
                    });
                }
                "break_now" => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = app.state::<Arc<timer::TimerState>>().inner().clone();
                        timer::force_break(app.clone(), state).await;
                    });
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray_icon, event| {
            if let tauri::tray::TrayIconEvent::Click { .. } = event {
                let app = tray_icon.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    window.show().ok();
                    window.set_focus().ok();
                }
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .setup(|app| {
            // Tray app: no Dock icon, no cmd-tab entry on macOS.
            #[cfg(target_os = "macos")]
            app.handle()
                .set_activation_policy(tauri::ActivationPolicy::Accessory)
                .ok();

            // Load persisted settings before anything can query the state.
            let settings = load_settings(app.handle());
            app.manage(Arc::new(timer::TimerState::with_settings(settings)));

            setup_tray(app.handle())?;

            // Hide main window on startup — lives in the tray
            if let Some(window) = app.get_webview_window("main") {
                // On macOS, hide from dock when window is hidden
                #[cfg(target_os = "macos")]
                {
                    window.hide().ok();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing a window hides it instead of destroying the
            // webview — quitting happens from the tray menu.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                window.hide().ok();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            get_status,
            update_settings,
            start_timer,
            stop_timer,
            trigger_break_now,
            dismiss_break,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Stretch Guard");
}
