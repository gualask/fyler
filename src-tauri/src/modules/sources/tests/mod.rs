use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::application::{files_from_paths_with_progress, FilesFromPathsResult, SourceRegistry};
use super::infrastructure::DiskSourceMetadata;

mod import;
mod preview;
mod protected_pdf;
mod registry;

/// Imports from disk into the registry, without progress.
fn files_from_paths(
    paths: impl IntoIterator<Item = String>,
    registry: &SourceRegistry,
) -> anyhow::Result<FilesFromPathsResult> {
    files_from_paths_with_progress(paths, registry, &DiskSourceMetadata, |_| {})
}

fn temp_path(name: &str, ext: &str) -> PathBuf {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_millis();
    std::env::temp_dir().join(format!("fyler-{name}-{millis}.{ext}"))
}
