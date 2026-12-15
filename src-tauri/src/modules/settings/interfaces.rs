//! Tauri adapters for persisted settings.

use crate::shared::error::AppError;

use super::application::{self, StoredSettings};
use super::infrastructure::TauriSettingsStore;

#[tauri::command]
/// Loads persisted settings through the settings module.
pub(crate) async fn load_settings(app: tauri::AppHandle) -> Result<StoredSettings, AppError> {
    let persistence = TauriSettingsStore::new(app);
    application::load_settings(&persistence)
}

#[tauri::command]
/// Saves persisted settings through the settings module.
pub(crate) async fn save_settings(
    app: tauri::AppHandle,
    settings: StoredSettings,
) -> Result<(), AppError> {
    let persistence = TauriSettingsStore::new(app);
    application::save_settings(&persistence, settings)
}
