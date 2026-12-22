use std::collections::HashSet;
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

use rayon::ThreadPoolBuilder;

mod pdf_memory;
mod planning;
mod processing;

use pdf_memory::{PdfMemory, PdfPermit};
use planning::{PlannedItem, SourceKind, WorkPlan, plan_run};
pub(crate) use planning::{lowercase_extension, source_raster_format};
use processing::{CompletedItem, process_one};

use super::pdf::MAX_PDF_SOURCE_BYTES;
#[cfg(test)]
use super::progress::NoopBatchProgress;
use super::{
    BatchCompressionRequest, BatchCompressionResult, BatchCompressionSession, BatchFileResult,
    BatchFileSystem, BatchProgressSink,
};
use crate::shared::raster_compression::CompressionPreset;

/// How many sources are compressed at once, and how many threads their work runs on.
const BATCH_WORKERS: usize = 2;

static BATCH_POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();

fn batch_pool() -> &'static rayon::ThreadPool {
    BATCH_POOL.get_or_init(|| {
        ThreadPoolBuilder::new()
            .num_threads(BATCH_WORKERS)
            .thread_name(|index| format!("fyler-batch-compression-{index}"))
            .build()
            .expect("failed to build batch compression threadpool")
    })
}

/// Compresses a mixed batch while allocating every output name before parallel work starts.
#[cfg(test)]
pub(crate) fn compress_batch<F: BatchFileSystem>(
    session: &BatchCompressionSession,
    filesystem: &F,
    request: BatchCompressionRequest,
) -> anyhow::Result<BatchCompressionResult> {
    compress_batch_with_progress(&NoopBatchProgress, session, filesystem, request)
}

pub(crate) fn compress_batch_with_progress<F: BatchFileSystem>(
    progress: &dyn BatchProgressSink,
    session: &BatchCompressionSession,
    filesystem: &F,
    request: BatchCompressionRequest,
) -> anyhow::Result<BatchCompressionResult> {
    validate_request(filesystem, &request)?;
    let _active_run = session.begin_run()?;
    let plans = plan_run(session, filesystem, &request);
    let pdf_memory = PdfMemory::default();
    let files = on_workers(plans, |plan| {
        let item = match plan {
            PlannedItem::Ready(work) => {
                let _permit = admit_pdf(filesystem, &pdf_memory, &work);
                batch_pool().install(|| process_one(filesystem, work))
            }
            PlannedItem::Immediate {
                result,
                settings,
                record,
            } => CompletedItem {
                result,
                settings,
                owned_output: None,
                record,
            },
        };
        if item.record {
            session.record(
                item.result.source_id.clone(),
                item.result.source_path.clone(),
                item.settings,
                item.owned_output,
                item.result.clone(),
            );
        }
        progress.file_completed(&item.result);
        item.result
    });
    Ok(BatchCompressionResult { files })
}

/// Takes the plans in order on [`BATCH_WORKERS`] threads and returns the results in that order.
///
/// These threads only wait: for a PDF to fit in memory, then for the pool that does the work.
fn on_workers(
    plans: Vec<PlannedItem>,
    process: impl Fn(PlannedItem) -> BatchFileResult + Sync,
) -> Vec<BatchFileResult> {
    let queue = Mutex::new(plans.into_iter().enumerate());
    let next = || queue.lock().unwrap_or_else(PoisonError::into_inner).next();
    let work = || {
        std::iter::from_fn(next)
            .map(|(index, plan)| (index, process(plan)))
            .collect::<Vec<_>>()
    };
    let mut results = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..BATCH_WORKERS).map(|_| scope.spawn(work)).collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect::<Vec<_>>()
    });
    results.sort_unstable_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}

/// Waits until a PDF fits beside the ones being compressed. A source of another kind takes no
/// share, and neither does a PDF that will not be read.
fn admit_pdf<'memory, F: BatchFileSystem>(
    filesystem: &F,
    memory: &'memory PdfMemory,
    plan: &WorkPlan,
) -> Option<PdfPermit<'memory>> {
    if plan.kind != SourceKind::Pdf {
        return None;
    }
    let size = filesystem.source_size(Path::new(&plan.source_path)).ok()?;
    (size <= MAX_PDF_SOURCE_BYTES).then(|| memory.admit(size))
}

fn validate_request<F: BatchFileSystem>(
    filesystem: &F,
    request: &BatchCompressionRequest,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        request.settings.preset != CompressionPreset::Original,
        "Original is not a batch compression preset"
    );
    let destination = Path::new(&request.destination_path);
    anyhow::ensure!(
        filesystem.is_directory(destination),
        "Batch destination is not an existing directory"
    );
    let mut ids = HashSet::with_capacity(request.files.len());
    for file in &request.files {
        anyhow::ensure!(!file.source_id.is_empty(), "Batch source identity is empty");
        anyhow::ensure!(
            ids.insert(file.source_id.as_str()),
            "Batch source identities must be unique"
        );
    }
    Ok(())
}
#[cfg(test)]
mod tests;
