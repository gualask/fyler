//! Batch compression: what is read at selection, the plan and processing of a run, its session.

mod contracts;
mod image;
mod inspection;
mod pdf;
mod ports;
mod progress;
mod run;
mod session;

pub(crate) use contracts::{
    BatchCompressionRequest, BatchCompressionResult, BatchCompressionSettings, BatchFailureReason,
    BatchFileResult, BatchFileStatus, BatchSkipReason, BatchSummary, PixelDimensions,
};
#[cfg(test)]
pub(crate) use image::RasterFileFormat;
pub(crate) use inspection::{
    inspect_source, requires_image_preview, selectable_extensions, PickedBatchSource,
};
#[cfg(test)]
pub(crate) use pdf::MAX_PDF_SOURCE_BYTES;
pub(crate) use ports::{BatchFileSystem, OutputCommitMode, SourceReadError};
pub(crate) use progress::BatchProgressSink;
pub(crate) use run::compress_batch_with_progress;
pub(crate) use session::BatchCompressionSession;
