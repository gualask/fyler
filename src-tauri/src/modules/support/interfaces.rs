//! Tauri adapters for support and diagnostics commands.

use std::env::consts::{ARCH, OS};

use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::shared::error::AppError;

use super::application::{self, AppMetadataPayload, NewIssueForm};
use super::infrastructure::TextFileOutput;

#[tauri::command]
/// Opens a native save dialog and writes the provided text file.
///
/// Returns the saved path (or empty string if cancelled).
pub(crate) async fn save_text_file(
    app: tauri::AppHandle,
    default_filename: String,
    filter_label: String,
    content: String,
) -> Result<String, AppError> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter(&filter_label, &["txt"])
        .set_file_name(&default_filename)
        .blocking_save_file()
        .and_then(|file| file.into_path().ok())
    else {
        return Ok(String::new());
    };

    let writer = TextFileOutput;
    application::save_text_file(&writer, &path, &content)?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
/// Returns build/runtime metadata for diagnostics and the Settings menu.
pub(crate) fn get_app_metadata(app: tauri::AppHandle) -> AppMetadataPayload {
    let package = app.package_info();
    application::app_metadata(
        package.name.clone(),
        package.version.to_string(),
        app.config().identifier.clone(),
        OS.to_string(),
        ARCH.to_string(),
    )
}

#[tauri::command]
/// Opens the new-issue form on GitHub and says whether the report is already written in it.
pub(crate) fn open_new_issue(
    app: tauri::AppHandle,
    title: String,
    body: String,
) -> Result<NewIssueForm, AppError> {
    let (page, form) = application::new_issue_page(&title, &body);
    open_in_browser(&app, &page)?;
    Ok(form)
}

#[tauri::command]
/// Opens the latest release on GitHub.
pub(crate) fn open_latest_release(app: tauri::AppHandle) -> Result<(), AppError> {
    open_in_browser(&app, application::LATEST_RELEASE_URL)
}

fn open_in_browser(app: &tauri::AppHandle, page: &str) -> Result<(), AppError> {
    app.opener()
        .open_url(page, None::<String>)
        .map_err(anyhow::Error::from)?;
    Ok(())
}
