mod commands;
mod eye_timer;
mod input_guard;
mod models;
mod system;
mod timer;
mod tray;
mod utils;

use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let countdown_i = MenuItem::with_id(app, "countdown", "timer stopped", false, None::<&str>)?;
    let show_i = MenuItem::with_id(app, "show", "Open Stretch Guard", true, None::<&str>)?;
    let pause_i = MenuItem::with_id(app, "pause", "Start Timer", true, None::<&str>)?;
    let break_i = MenuItem::with_id(app, "break_now", "Take a Break Now", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[&countdown_i, &show_i, &pause_i, &break_i, &sep, &quit_i],
    )?;

    app.manage(tray::TrayItems {
        countdown: countdown_i,
        pause: pause_i,
    });

    // NOTE: there must be no "trayIcon" section in tauri.conf.json.
    // When one exists, Tauri auto-creates an icon-only tray (no menu)
    // before setup runs, and the tray built here stays invisible.
    TrayIconBuilder::with_id("main")
        .icon(
            app.default_window_icon()
                .expect("app icon not found")
                .clone(),
        )
        .icon_as_template(true)
        .tooltip("Stretch Guard — protecting your posture & eyes")
        .menu(&menu)
        .show_menu_on_left_click(true)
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
                        if state.is_paused() {
                            timer::resume_timer(app.clone(), state).await;
                        } else if state.is_running() {
                            timer::pause_timer(app.clone(), state).await;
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
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Tray app: no Dock icon, no cmd-tab entry on macOS.
            #[cfg(target_os = "macos")]
            app.handle()
                .set_activation_policy(tauri::ActivationPolicy::Accessory)
                .ok();

            // Load persisted settings before anything can query the state.
            let settings = utils::load_settings(app.handle());
            let needs_onboarding = !settings.onboarded;
            app.manage(Arc::new(timer::TimerState::with_settings(settings)));

            // Ambient 20-20-20 card cadence. Independent of the stretch
            // loop; it idles whenever the stretch timer is stopped.
            let eye_state = app
                .state::<Arc<timer::TimerState>>()
                .inner()
                .clone();
            tauri::async_runtime::spawn(eye_timer::run(
                app.handle().clone(),
                eye_state,
            ));

            setup_tray(app.handle())?;

            // First run gets the care-focus question; everyone else keeps
            // the tray-first behavior. The main window config already
            // starts hidden, so this only shows it for a fresh install.
            if needs_onboarding {
                if let Some(window) = app.get_webview_window("main") {
                    window.show().ok();
                    window.set_focus().ok();
                }
            } else {
                #[cfg(target_os = "macos")]
                if let Some(window) = app.get_webview_window("main") {
                    window.hide().ok();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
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
            commands::pause_timer,
            commands::resume_timer,
            commands::stop_timer,
            commands::trigger_break_now,
            commands::complete_break,
            commands::arm_break_guard,
            commands::dismiss_break,
            commands::get_input_guard_status,
            commands::open_accessibility_settings,
            commands::open_camera_settings,
            commands::dismiss_eye_break,
            commands::preview_eye_break,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Stretch Guard");
}
