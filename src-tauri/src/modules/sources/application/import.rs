use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use rayon::ThreadPoolBuilder;
use rayon::prelude::*;

use super::contracts::{PasswordProtectedFile, SkippedFile, SourceFile};
use super::import_candidates::{ImportResults, collect_import_results, registered_file_from_path};
use super::ports::{ImagePreviewBytes, SourceImport, SourceRegistration};
use super::registry::{ImportReservation, SourceRegistry};

/// Result of an import operation executed from filesystem paths.
pub struct FilesFromPathsResult {
    /// Successfully imported files (in no particular order).
    pub files: Vec<SourceFile>,
    /// PDFs that require a password before they can be imported.
    pub password_required: Vec<PasswordProtectedFile>,
    /// Files that were skipped, plus a reason suitable for UI messaging.
    pub skipped: Vec<SkippedFile>,
    /// IDs of the sources that were imported before and asked for again.
    pub already_open: Vec<String>,
}

/// Progress for a filesystem import batch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImportProgress {
    pub completed: usize,
    pub total: usize,
}

static IMPORT_POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();

struct ImportPathReservations<'registry> {
    registry: &'registry SourceRegistry,
    paths: Vec<String>,
    already_open: Vec<String>,
    finished: bool,
}

impl<'registry> ImportPathReservations<'registry> {
    fn new(registry: &'registry SourceRegistry, paths: impl IntoIterator<Item = String>) -> Self {
        let ImportReservation {
            paths,
            already_open,
        } = registry.reserve_import_paths(paths);
        Self {
            registry,
            paths,
            already_open,
            finished: false,
        }
    }

    fn paths(&self) -> &[String] {
        &self.paths
    }

    fn finish(
        mut self,
        entries: Vec<SourceRegistration>,
        previews: Vec<(String, ImagePreviewBytes)>,
        password_required_paths: &[String],
    ) {
        self.registry
            .finish_import_batch(&self.paths, entries, previews, password_required_paths);
        self.finished = true;
    }
}

impl Drop for ImportPathReservations<'_> {
    fn drop(&mut self) {
        if !self.finished {
            self.registry.cancel_import_paths(&self.paths);
        }
    }
}

fn import_pool() -> &'static rayon::ThreadPool {
    IMPORT_POOL.get_or_init(|| {
        // Keep a small dedicated pool to avoid oversubscribing the system during import.
        ThreadPoolBuilder::new()
            .num_threads(4)
            .thread_name(|index| format!("fyler-import-{index}"))
            .build()
            .expect("failed to build import threadpool")
    })
}

/// Imports sources from paths into the registry and reports each completed candidate.
///
/// Paths are deduplicated; an already-registered path is not read again, and its source is reported.
/// The callback can run concurrently on the dedicated import pool. Every completed count is
/// reported once and includes skipped and password-protected files; consumers should tolerate
/// out-of-order delivery.
pub fn files_from_paths_with_progress<P, F>(
    paths: impl IntoIterator<Item = String>,
    registry: &SourceRegistry,
    files: &F,
    on_progress: P,
) -> anyhow::Result<FilesFromPathsResult>
where
    P: Fn(ImportProgress) + Sync,
    F: SourceImport,
{
    let mut reservations = ImportPathReservations::new(registry, paths);
    let already_open = std::mem::take(&mut reservations.already_open);
    let total = reservations.paths().len();
    on_progress(ImportProgress {
        completed: 0,
        total,
    });
    let completed = AtomicUsize::new(0);
    let results = import_pool().install(|| {
        reservations
            .paths()
            .to_vec()
            .into_par_iter()
            .map(|path| {
                let result = registered_file_from_path(files, path);
                let completed = completed.fetch_add(1, Ordering::Relaxed) + 1;
                on_progress(ImportProgress { completed, total });
                result
            })
            .collect::<Vec<_>>()
    });
    let ImportResults {
        entries,
        password_required,
        skipped,
    } = collect_import_results(results);

    let registrations = entries
        .iter()
        .map(|entry| entry.registration.clone())
        .collect();
    let previews = entries
        .iter()
        .filter_map(|entry| {
            entry
                .preview
                .as_ref()
                .map(|preview| (entry.registration.source.id.clone(), preview.clone()))
        })
        .collect();
    let pending_paths = password_required
        .iter()
        .map(|file| file.original_path.clone())
        .collect::<Vec<_>>();
    reservations.finish(registrations, previews, &pending_paths);

    Ok(FilesFromPathsResult {
        files: entries
            .into_iter()
            .map(|entry| entry.registration.source)
            .collect(),
        password_required,
        skipped,
        already_open,
    })
}
