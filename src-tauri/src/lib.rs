mod commands;
mod models;
mod system;
mod timer;
mod utils;

use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_i = MenuItem::with_id(app, "show", "Open Stretch Guard", true, None::<&str>)?;
    let pause_i = MenuItem::with_id(app, "pause", "Pause", true, None::<&str>)?;
    let break_i = MenuItem::with_id(app, "break_now", "Take a Break Now", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_i, &pause_i, &break_i, &quit_i])?;

    let _tray = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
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
            // Left click toggles the settings window, anchored just below
            // the tray icon so it appears on the display you clicked.
            // Right click opens the menu (see show_menu_on_left_click).
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Down,
                rect,
                ..
            } = event
            {
                let app = tray_icon.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    if window.is_visible().unwrap_or(false) {
                        window.hide().ok();
                        return;
                    }
                    // Anchor the window just below the tray icon.
                    let scale = window.scale_factor().unwrap_or(1.0);
                    let (icon_x, icon_y, icon_w, icon_h) = match (&rect.position, &rect.size) {
                        (tauri::Position::Physical(p), tauri::Size::Physical(s)) => {
                            (p.x as f64, p.y as f64, s.width as f64, s.height as f64)
                        }
                        (tauri::Position::Logical(p), tauri::Size::Logical(s)) => (
                            p.to_physical(scale).x,
                            p.to_physical(scale).y,
                            s.to_physical(scale).width,
                            s.to_physical(scale).height,
                        ),
                        _ => return,
                    };
                    let win_size = window.outer_size().unwrap_or_default();
                    let x = icon_x + (icon_w - win_size.width as f64) / 2.0;
                    let y = icon_y + icon_h + 8.0;
                    window
                        .set_position(tauri::PhysicalPosition::new(
                            x.max(8.0) as i32,
                            y.max(8.0) as i32,
                        ))
                        .ok();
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
            let settings = utils::load_settings(app.handle());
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
            commands::get_settings,
            commands::get_status,
            commands::update_settings,
            commands::start_timer,
            commands::stop_timer,
            commands::trigger_break_now,
            commands::dismiss_break,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Stretch Guard");
}
