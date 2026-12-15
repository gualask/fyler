//! Tauri commands for batch compression.

use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::modules::sources::ImportProgress;
use crate::modules::sources::interfaces::{
    authorize_picked_files, authorized_drop_paths, emit_import_progress, emit_import_warning,
};
use crate::shared::error::{AppError, UserFacingError, UserFacingErrorCode};

use super::application::{
    BatchCompressionRequest, BatchCompressionResult, BatchCompressionSession, BatchFileResult,
    BatchProgressSink, PickedBatchSource, compress_batch_with_progress as compress_batch_use_case,
    inspect_source, requires_image_preview, selectable_extensions,
};
use super::infrastructure::{BatchDestinationAuthorizations, NativeBatchFileSystem};

const BATCH_FILE_COMPLETED_EVENT: &str = "batch-compression-file-completed";

struct TauriBatchProgressSink {
    app: tauri::AppHandle,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct BatchFileCompletedEvent {
    version: u8,
    file: BatchFileResult,
}

impl BatchProgressSink for TauriBatchProgressSink {
    fn file_completed(&self, result: &BatchFileResult) {
        let _ = self.app.emit(
            BATCH_FILE_COMPLETED_EVENT,
            BatchFileCompletedEvent {
                version: 1,
                file: result.clone(),
            },
        );
    }
}

async fn inspect_sources(
    app: &tauri::AppHandle,
    paths: Vec<String>,
) -> Result<Vec<PickedBatchSource>, AppError> {
    let progress_app = app.clone();
    let total = paths.len();
    let sources = tauri::async_runtime::spawn_blocking(move || {
        emit_import_progress(
            &progress_app,
            ImportProgress {
                completed: 0,
                total,
            },
        );
        let mut completed = 0;
        paths
            .into_iter()
            .map(std::path::PathBuf::from)
            .map(|path| {
                let needs_preview = requires_image_preview(&path);
                let source = inspect_source(&NativeBatchFileSystem, path);
                if !needs_preview {
                    completed += 1;
                    emit_import_progress(&progress_app, ImportProgress { completed, total });
                }
                source
            })
            .collect()
    })
    .await
    .map_err(anyhow::Error::from)?;
    Ok(sources)
}

#[tauri::command]
/// Selects source files without importing them into another workflow's registry.
///
/// A file that cannot be resolved or authorized is skipped by itself and reported.
pub async fn pick_batch_compression_sources(
    app: tauri::AppHandle,
    filter_label: String,
) -> Result<Vec<PickedBatchSource>, AppError> {
    let files = app
        .dialog()
        .file()
        .add_filter(&filter_label, &selectable_extensions())
        .blocking_pick_files()
        .unwrap_or_default();
    let (paths, skipped) = authorize_picked_files(&app, files);
    let sources = inspect_sources(&app, paths).await?;
    emit_import_warning(&app, &skipped);
    Ok(sources)
}

#[tauri::command]
/// Inspects files received from native drag-and-drop.
///
/// This command grants no access: it inspects only the paths the native drop already authorized.
/// The others are skipped one by one and reported.
pub async fn inspect_batch_compression_sources(
    app: tauri::AppHandle,
    paths: Vec<String>,
) -> Result<Vec<PickedBatchSource>, AppError> {
    let (paths, skipped) = authorized_drop_paths(&app, paths);
    let sources = inspect_sources(&app, paths).await?;
    emit_import_warning(&app, &skipped);
    Ok(sources)
}

#[tauri::command]
/// Selects and authorizes an exact destination directory for batch outputs.
pub async fn pick_batch_compression_destination(
    app: tauri::AppHandle,
    destinations: State<'_, BatchDestinationAuthorizations>,
) -> Result<String, AppError> {
    let path = app
        .dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|folder| folder.into_path().ok())
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();
    if !path.is_empty() {
        destinations.authorize(path.clone());
    }
    Ok(path)
}

#[tauri::command]
/// Executes one mixed compression run on a bounded native worker pool.
pub async fn compress_batch(
    app: tauri::AppHandle,
    req: BatchCompressionRequest,
    destinations: State<'_, BatchDestinationAuthorizations>,
    session: State<'_, BatchCompressionSession>,
    filesystem: State<'_, NativeBatchFileSystem>,
) -> Result<BatchCompressionResult, AppError> {
    if !destinations.contains(&req.destination_path) {
        return Err(anyhow::Error::new(UserFacingError::new(
            UserFacingErrorCode::OutputPathNotAuthorized,
        ))
        .into());
    }
    for file in &req.files {
        if !app.asset_protocol_scope().is_allowed(&file.source_path) {
            return Err(anyhow::Error::new(UserFacingError::new(
                UserFacingErrorCode::SourceNotFound,
            ))
            .into());
        }
    }

    let progress = TauriBatchProgressSink { app };
    let session = session.inner().clone();
    let filesystem = *filesystem.inner();
    tauri::async_runtime::spawn_blocking(move || {
        compress_batch_use_case(&progress, &session, &filesystem, req)
    })
    .await
    .map_err(anyhow::Error::from)?
    .map_err(Into::into)
}
