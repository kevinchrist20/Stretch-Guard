mod models;
mod system;
mod timer;

use models::AppSettings;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager,
};

#[tauri::command]
async fn get_settings(
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<AppSettings, String> {
    let settings = state.settings.lock().await.clone();
    Ok(AppSettings {
        is_running: state.running.load(Ordering::SeqCst),
        ..settings
    })
}

#[tauri::command]
async fn update_settings(
    settings: AppSettings,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    let mut current = state.settings.lock().await;
    current.interval_minutes = settings.interval_minutes;
    current.break_minutes = settings.break_minutes;
    current.camera_enabled = settings.camera_enabled;
    Ok(())
}

#[tauri::command]
async fn start_timer(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    let state = Arc::clone(&state);
    timer::start_timer(app, state).await;
    Ok(())
}

#[tauri::command]
async fn stop_timer(state: tauri::State<'_, Arc<timer::TimerState>>) -> Result<(), String> {
    let state = Arc::clone(&state);
    timer::stop_timer(state).await;
    Ok(())
}

#[tauri::command]
async fn trigger_break_now(
    app: AppHandle,
    state: tauri::State<'_, Arc<timer::TimerState>>,
) -> Result<(), String> {
    let state_clone = Arc::clone(&state);

    // Stop current timer, start a break immediately
    timer::stop_timer(state_clone.clone()).await;

    let settings = state_clone.settings.lock().await.clone();
    let break_secs = (settings.break_minutes as u64) * 60;

    app.emit(
        "break-started",
        models::BreakEvent {
            duration_secs: break_secs,
            suggestion: "Take a moment to stand, stretch, and breathe 🌿".to_string(),
        },
    )
    .map_err(|e| e.to_string())?;

    if let Some(window) = app.get_webview_window("main") {
        window.show().ok();
        window.set_focus().ok();
    }

    Ok(())
}

#[tauri::command]
async fn dismiss_break(state: tauri::State<'_, Arc<timer::TimerState>>) -> Result<(), String> {
    state.on_break.store(false, Ordering::SeqCst);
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
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    window.show().unwrap();
                    window.set_focus().unwrap();
                }
            }
            "pause" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<Arc<timer::TimerState>>();
                    if state.running.load(Ordering::SeqCst) {
                        timer::stop_timer(Arc::clone(&state)).await;
                    } else {
                        let state_clone = Arc::clone(&state);
                        timer::start_timer(app.clone(), state_clone).await;
                    }
                });
            }
            "break_now" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<Arc<timer::TimerState>>();
                    let settings = state.settings.lock().await.clone();
                    let break_secs = (settings.break_minutes as u64) * 60;
                    app.emit(
                        "break-started",
                        models::BreakEvent {
                            duration_secs: break_secs,
                            suggestion: "Time for a stretch! 🌿".to_string(),
                        },
                    )
                    .ok();
                    if let Some(window) = app.get_webview_window("main") {
                        window.show().ok();
                        window.set_focus().ok();
                    }
                });
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray_icon, event| {
            if let tauri::tray::TrayIconEvent::Click { .. } = event {
                let app = tray_icon.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    window.show().unwrap();
                    window.set_focus().unwrap();
                }
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let timer_state = Arc::new(timer::TimerState::new());

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .manage(timer_state)
        .setup(|app| {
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
        .invoke_handler(tauri::generate_handler![
            get_settings,
            update_settings,
            start_timer,
            stop_timer,
            trigger_break_now,
            dismiss_break,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Stretch Guard");
}
