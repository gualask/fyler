//! Batch compression: what is read at selection, the plan and processing of a run, its session.

mod contracts;
mod image;
mod inspection;
mod pdf;
mod ports;
mod progress;
mod run;
mod session;

#[cfg(test)]
pub(crate) use contracts::SelectionRefusal;
pub(crate) use contracts::{
    BatchCompressionRequest, BatchCompressionResult, BatchCompressionSettings, BatchFailureReason,
    BatchFileResult, BatchFileStatus, BatchSkipReason, PixelDimensions,
};
#[cfg(test)]
pub(crate) use image::RasterFileFormat;
pub(crate) use inspection::{
    PickedBatchSource, inspect_source, is_selectable, requires_image_preview, selectable_extensions,
};
#[cfg(test)]
pub(crate) use pdf::MAX_PDF_SOURCE_BYTES;
pub(crate) use ports::{BatchFileSystem, OutputCommitMode, SourceReadError};
pub(crate) use progress::BatchProgressSink;
pub(crate) use run::compress_batch_with_progress;
pub(crate) use session::BatchCompressionSession;
