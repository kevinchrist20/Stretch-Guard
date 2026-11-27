use crate::models::AppSettings;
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
    AppSettings {
        interval_minutes: num("interval_minutes").unwrap_or(60),
        break_minutes: num("break_minutes").unwrap_or(10),
        camera_enabled: store
            .get("camera_enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    }
}

/// Persists settings to the store and flushes to disk.
pub fn save_settings(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let store = app.store(SETTINGS_STORE).map_err(|e| e.to_string())?;
    store.set("interval_minutes", serde_json::json!(settings.interval_minutes));
    store.set("break_minutes", serde_json::json!(settings.break_minutes));
    store.set("camera_enabled", serde_json::json!(settings.camera_enabled));
    store.save().map_err(|e| e.to_string())
}
