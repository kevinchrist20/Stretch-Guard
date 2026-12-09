use crate::models::{AppSettings, CareFocus};
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

const SETTINGS_STORE: &str = "settings.json";

/// Loads persisted settings, falling back to defaults for missing keys
/// or an unreadable store.
pub fn load_settings(app: &AppHandle) -> AppSettings {
    let Ok(store) = app.store(SETTINGS_STORE) else {
        return AppSettings::default();
    };
    let num = |key: &str| store.get(key).and_then(|v| v.as_u64()).map(|v| v as u32);
    let care_focus: CareFocus = store
        .get("care_focus")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    AppSettings {
        interval_minutes: num("interval_minutes").unwrap_or(60),
        break_minutes: num("break_minutes").unwrap_or(10),
        camera_enabled: store
            .get("camera_enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        care_focus,
        eye_interval_minutes: num("eye_interval_minutes")
            .unwrap_or(20)
            .clamp(20, 60),
    }
}

/// Persists settings to the store and flushes to disk.
pub fn save_settings(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let store = app.store(SETTINGS_STORE).map_err(|e| e.to_string())?;
    store.set("interval_minutes", serde_json::json!(settings.interval_minutes));
    store.set("break_minutes", serde_json::json!(settings.break_minutes));
    store.set("camera_enabled", serde_json::json!(settings.camera_enabled));
    store.set("care_focus", serde_json::json!(settings.care_focus));
    store.set(
        "eye_interval_minutes",
        serde_json::json!(settings.eye_interval_minutes),
    );
    store.save().map_err(|e| e.to_string())
}
