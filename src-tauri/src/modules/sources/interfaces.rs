//! Tauri commands for sources: dialogs, drops, unlock, release and previews.

use std::path::Path;

use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::shared::error::{AppError, UserFacingError, UserFacingErrorCode};
use crate::shared::filesystem::file_name;

use super::application::{
    FilesFromPathsResult, IMAGE_EXTENSIONS, ImportProgress, OpenFilesResult, SkippedFile,
    SkippedFileReason, SourceFile, SourceRegistry,
    discard_pending_sources as discard_pending_sources_use_case, files_from_paths_with_progress,
    image_preview, image_preview_for_path, release_sources as release_sources_use_case,
    unlock_pdf_source as unlock_pdf_source_use_case,
};
use super::infrastructure::DiskSourceMetadata;

fn source_not_found_error() -> anyhow::Error {
    anyhow::Error::new(UserFacingError::new(UserFacingErrorCode::SourceNotFound))
}

const MAX_IMPORT_PROGRESS_UPDATES: usize = 100;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportWarningPayload {
    kind: &'static str,
    skipped_count: usize,
    preview: Vec<SkippedFile>,
    has_more: bool,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportProgressPayload {
    completed: usize,
    total: usize,
}

pub(crate) fn emit_import_warning(app: &tauri::AppHandle, skipped: &[SkippedFile]) {
    if skipped.is_empty() {
        return;
    }

    let _ = app.emit(
        "app-status",
        ImportWarningPayload {
            kind: "import-warning",
            skipped_count: skipped.len(),
            preview: skipped.iter().take(2).cloned().collect(),
            has_more: skipped.len() > 2,
        },
    );
}

pub(crate) fn emit_import_progress(app: &tauri::AppHandle, progress: ImportProgress) {
    let update_interval = progress.total.div_ceil(MAX_IMPORT_PROGRESS_UPDATES);
    let should_emit = progress.completed == 0
        || progress.completed == progress.total
        || (update_interval > 0 && progress.completed.is_multiple_of(update_interval));
    if !should_emit {
        return;
    }

    let _ = app.emit(
        "import-progress",
        ImportProgressPayload {
            completed: progress.completed,
            total: progress.total,
        },
    );
}

fn finalize_import(
    app: &tauri::AppHandle,
    result: FilesFromPathsResult,
    extra_skipped: Vec<SkippedFile>,
) -> OpenFilesResult {
    let mut skipped = extra_skipped;
    skipped.extend(result.skipped);
    emit_import_warning(app, &skipped);
    OpenFilesResult {
        files: result.files,
        password_required: result.password_required,
        skipped_errors: skipped,
        already_open: result.already_open,
    }
}

async fn import_paths_with_progress(
    app: &tauri::AppHandle,
    paths: Vec<String>,
    registry: SourceRegistry,
    extra_skipped: Vec<SkippedFile>,
) -> Result<OpenFilesResult, AppError> {
    let progress_app = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        files_from_paths_with_progress(paths, &registry, &DiskSourceMetadata, |progress| {
            emit_import_progress(&progress_app, progress);
        })
    })
    .await
    .map_err(anyhow::Error::from)??;

    Ok(finalize_import(app, result, extra_skipped))
}

fn empty_open_files_result() -> OpenFilesResult {
    OpenFilesResult {
        files: vec![],
        password_required: vec![],
        skipped_errors: vec![],
        already_open: vec![],
    }
}

fn ensure_path_is_authorized(app: &tauri::AppHandle, path: &str) -> anyhow::Result<()> {
    if app.asset_protocol_scope().is_allowed(path) {
        Ok(())
    } else {
        Err(source_not_found_error())
    }
}

/// Splits dropped paths into the ones the scope already knows and the ones to skip.
///
/// Tauri authorizes the files of a native drop before the webview learns their paths, so a path
/// the scope does not know did not come from the user: it is not opened, and it is reported.
fn split_dropped_paths(
    paths: Vec<String>,
    is_authorized: impl Fn(&str) -> bool,
) -> (Vec<String>, Vec<SkippedFile>) {
    let mut authorized = Vec::with_capacity(paths.len());
    let mut skipped = Vec::new();

    for path in paths {
        if is_authorized(&path) {
            authorized.push(path);
        } else {
            skipped.push(SkippedFile {
                name: file_name(Path::new(&path)),
                reason: SkippedFileReason::PathError,
                detail: None,
            });
        }
    }

    (authorized, skipped)
}

/// Keeps the dropped paths a native drop authorized; the others are skipped one by one.
pub(crate) fn authorized_drop_paths(
    app: &tauri::AppHandle,
    paths: Vec<String>,
) -> (Vec<String>, Vec<SkippedFile>) {
    let scope = app.asset_protocol_scope();
    split_dropped_paths(paths, |path| scope.is_allowed(path))
}

/// Resolves and authorizes picked files; one that fails is skipped by itself, the others stay.
fn split_picked_files<E: std::fmt::Display>(
    files: Vec<FilePath>,
    authorize: impl Fn(&Path) -> Result<(), E>,
) -> (Vec<String>, Vec<SkippedFile>) {
    let mut skipped = Vec::new();
    let paths = files
        .into_iter()
        .filter_map(|file| match file.into_path() {
            Ok(path) => match authorize(&path) {
                Ok(()) => Some(path.to_string_lossy().to_string()),
                Err(error) => {
                    eprintln!("[warn] Failed to authorize selected file: {error}");
                    skipped.push(SkippedFile {
                        name: file_name(&path),
                        reason: SkippedFileReason::PathError,
                        detail: None,
                    });
                    None
                }
            },
            Err(e) => {
                eprintln!("[warn] Failed to resolve file path: {e}");
                skipped.push(SkippedFile {
                    name: String::new(),
                    reason: SkippedFileReason::PathError,
                    detail: Some(e.to_string()),
                });
                None
            }
        })
        .collect();

    (paths, skipped)
}

/// Authorizes the files of a native picker for this session.
pub(crate) fn authorize_picked_files(
    app: &tauri::AppHandle,
    files: Vec<FilePath>,
) -> (Vec<String>, Vec<SkippedFile>) {
    let scope = app.asset_protocol_scope();
    split_picked_files(files, |path| scope.allow_file(path))
}

#[tauri::command]
/// Opens a native file picker dialog and imports the selected files, or the one file it lets the
/// user select when `multiple` is false.
///
/// Import is performed on a blocking thread to avoid stalling the UI thread.
pub async fn open_files_dialog(
    app: tauri::AppHandle,
    filter_label: String,
    multiple: bool,
    registry: State<'_, SourceRegistry>,
) -> Result<OpenFilesResult, AppError> {
    let mut filter_exts = vec!["pdf"];
    filter_exts.extend_from_slice(IMAGE_EXTENSIONS);

    let dialog = app.dialog().file().add_filter(&filter_label, &filter_exts);
    let files = if multiple {
        dialog.blocking_pick_files().unwrap_or_default()
    } else {
        dialog.blocking_pick_file().into_iter().collect()
    };

    if files.is_empty() {
        // The user cancelled.
        return Ok(empty_open_files_result());
    }

    let (paths, path_skipped) = authorize_picked_files(&app, files);
    import_paths_with_progress(&app, paths, registry.inner().clone(), path_skipped).await
}

#[tauri::command]
/// Imports files from the provided filesystem paths (used for drag&drop / CLI integrations).
pub async fn open_files_from_paths(
    app: tauri::AppHandle,
    paths: Vec<String>,
    registry: State<'_, SourceRegistry>,
) -> Result<OpenFilesResult, AppError> {
    let (paths, path_skipped) = authorized_drop_paths(&app, paths);
    import_paths_with_progress(&app, paths, registry.inner().clone(), path_skipped).await
}

#[tauri::command]
/// Unlocks and registers one password-protected PDF.
pub async fn unlock_pdf_source(
    app: tauri::AppHandle,
    path: String,
    password: String,
    registry: State<'_, SourceRegistry>,
) -> Result<SourceFile, AppError> {
    ensure_path_is_authorized(&app, &path)?;
    let registry = registry.inner().clone();
    let pending_path = path.clone();
    let task_registry = registry.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        unlock_pdf_source_use_case(&task_registry, &DiskSourceMetadata, path, password)
    })
    .await;
    match result {
        Ok(result) => result.map_err(Into::into),
        Err(error) => {
            registry.restore_pending_unlock(&pending_path);
            Err(anyhow::Error::from(error).into())
        }
    }
}

#[tauri::command]
/// Releases password-protected imports that the user chose to skip.
pub fn discard_pending_sources(paths: Vec<String>, registry: State<'_, SourceRegistry>) {
    discard_pending_sources_use_case(registry.inner(), &paths);
}

#[tauri::command]
/// Releases all backend resources associated with the given file IDs.
///
/// The frontend calls this when a source is removed from the session.
pub fn release_sources(file_ids: Vec<String>, registry: State<'_, SourceRegistry>) {
    release_sources_use_case(registry.inner(), &file_ids);
}

#[tauri::command]
/// Returns a retained import preview or generates a bounded preview for an authorized path.
pub async fn get_image_preview(
    app: tauri::AppHandle,
    file_id: String,
    original_path: Option<String>,
    max_side: Option<u32>,
    registry: State<'_, SourceRegistry>,
) -> Result<tauri::ipc::Response, AppError> {
    let bytes = match (original_path, max_side) {
        (Some(path), Some(max_side)) => {
            if !app.asset_protocol_scope().is_allowed(&path) {
                return Err(source_not_found_error().into());
            }
            tauri::async_runtime::spawn_blocking(move || {
                image_preview_for_path(&path, max_side.clamp(32, 1600))
            })
            .await
            .map_err(anyhow::Error::from)??
        }
        _ => image_preview(registry.inner(), &file_id),
    };
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use tauri_plugin_dialog::FilePath;

    use super::{SkippedFile, SkippedFileReason, split_dropped_paths, split_picked_files};

    fn reported(skipped: &[SkippedFile]) -> Vec<(&str, SkippedFileReason)> {
        skipped
            .iter()
            .map(|file| (file.name.as_str(), file.reason))
            .collect()
    }

    #[test]
    fn dropped_paths_the_scope_does_not_know_are_skipped_and_reported() {
        let paths = vec![
            "/home/user/scan.pdf".to_string(),
            "/home/user/.ssh/id_ed25519".to_string(),
        ];

        let (kept, skipped) = split_dropped_paths(paths, |path| path == "/home/user/scan.pdf");

        assert_eq!(kept, ["/home/user/scan.pdf"]);
        assert_eq!(
            reported(&skipped),
            [("id_ed25519", SkippedFileReason::PathError)]
        );
    }

    #[test]
    fn a_picked_file_that_cannot_be_used_is_skipped_by_itself() -> anyhow::Result<()> {
        let files = vec![
            FilePath::Path(PathBuf::from("/home/user/first.pdf")),
            FilePath::Path(PathBuf::from("/home/user/refused.pdf")),
            FilePath::Url("content://media/unresolved".parse()?),
            FilePath::Path(PathBuf::from("/home/user/last.pdf")),
        ];

        let (kept, skipped) = split_picked_files(files, |path| {
            if path == Path::new("/home/user/refused.pdf") {
                Err("refused")
            } else {
                Ok(())
            }
        });

        assert_eq!(kept, ["/home/user/first.pdf", "/home/user/last.pdf"]);
        assert_eq!(
            reported(&skipped),
            [
                ("refused.pdf", SkippedFileReason::PathError),
                ("", SkippedFileReason::PathError),
            ]
        );
        Ok(())
    }
}
