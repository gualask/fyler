use std::path::{Path, PathBuf};

use crate::modules::batch_compression::application::image::{
    RasterFileFormat, StandaloneImageRequest, StandaloneImageResult, UnsupportedImageReason,
    compress_standalone_image,
};
use crate::modules::batch_compression::application::pdf::{
    MAX_PDF_SOURCE_BYTES, PdfSkipReason, StandalonePdfRequest, StandalonePdfResult,
    compress_standalone_pdf,
};
use crate::modules::batch_compression::application::session::RelevantSettings;
use crate::modules::batch_compression::application::{
    BatchFailureReason, BatchFileResult, BatchFileStatus, BatchFileSystem, BatchSkipReason,
    PixelDimensions, SourceReadError,
};
use crate::shared::raster_compression::{DecodeEntry, enter_image_decode, max_source_image_bytes};

use super::planning::{SourceKind, WorkPlan};

/// How much of a source a run reads before failing it as too large.
fn max_source_bytes(kind: SourceKind) -> u64 {
    match kind {
        SourceKind::Pdf => MAX_PDF_SOURCE_BYTES,
        SourceKind::Image { source_format } => {
            max_source_image_bytes(Some(source_format.decoder()))
        }
        SourceKind::Unsupported => max_source_image_bytes(None),
    }
}

pub(super) struct CompletedItem {
    pub(super) result: BatchFileResult,
    pub(super) settings: RelevantSettings,
    pub(super) owned_output: Option<PathBuf>,
    pub(super) record: bool,
}

/// Reads a source and compresses it. The size of the source comes along.
fn compress_source<F: BatchFileSystem>(
    filesystem: &F,
    plan: &WorkPlan,
) -> Result<(u64, Produced), SourceReadError> {
    let read =
        || filesystem.read_limited(Path::new(&plan.source_path), max_source_bytes(plan.kind));
    let size = |bytes: &[u8]| u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    match plan.kind {
        SourceKind::Pdf => {
            let bytes = read()?;
            Ok((size(&bytes), process_pdf(plan, &bytes)))
        }
        SourceKind::Image { .. } => {
            let entry = enter_image_decode();
            let bytes = read()?;
            Ok((size(&bytes), process_image(plan, &bytes, entry)))
        }
        SourceKind::Unsupported => unreachable!("unsupported inputs are resolved while planning"),
    }
}

pub(super) fn process_one<F: BatchFileSystem>(filesystem: &F, plan: WorkPlan) -> CompletedItem {
    let (original_bytes, produced) = match compress_source(filesystem, &plan) {
        Ok(compressed) => compressed,
        Err(SourceReadError::TooLarge) => {
            return failed_item(&plan, None, BatchFailureReason::SourceTooLarge);
        }
        Err(SourceReadError::Unreadable) => {
            return failed_item(&plan, None, BatchFailureReason::SourceUnreadable);
        }
    };
    let Produced::Output {
        bytes,
        status,
        original_dimensions,
        output_dimensions,
        page_count,
        format,
    } = produced
    else {
        return complete_non_output(plan, produced, original_bytes);
    };

    let output_slot = format
        .and_then(|format| {
            plan.output_slots
                .iter()
                .find(|slot| output_extension_matches_format(&slot.path, format))
        })
        .or_else(|| (format.is_none()).then(|| &plan.output_slots[0]));
    // The source no longer holds the format its output names were planned for.
    let Some(output_slot) = output_slot else {
        return failed_item(
            &plan,
            Some(original_bytes),
            BatchFailureReason::CompressionFailed,
        );
    };
    if filesystem
        .commit(&output_slot.path, &bytes, output_slot.mode)
        .is_err()
    {
        return failed_item(
            &plan,
            Some(original_bytes),
            BatchFailureReason::OutputNotWritten,
        );
    }
    if let Some(previous) = plan.previous_output.as_ref().filter(|previous| {
        **previous != output_slot.path && previous.parent() == output_slot.path.parent()
    }) && filesystem.remove_owned(previous).is_err()
    {
        // Best effort: the new output goes too, so the file keeps the one output it had.
        let _rollback = filesystem.remove_owned(&output_slot.path);
        return failed_item(
            &plan,
            Some(original_bytes),
            BatchFailureReason::OutputNotWritten,
        );
    }

    let output_bytes = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let committed_path = output_slot.path.clone();
    let output_path = committed_path.to_string_lossy().to_string();
    CompletedItem {
        result: BatchFileResult {
            source_id: plan.source_id,
            source_path: plan.source_path,
            output_path: Some(output_path),
            status,
            skip_reason: None,
            failure_reason: None,
            original_bytes: Some(original_bytes),
            output_bytes: Some(output_bytes),
            original_dimensions,
            output_dimensions,
            page_count,
        },
        settings: plan.settings,
        owned_output: Some(committed_path),
        record: true,
    }
}

enum Produced {
    Output {
        bytes: Vec<u8>,
        status: BatchFileStatus,
        original_dimensions: Option<PixelDimensions>,
        output_dimensions: Option<PixelDimensions>,
        page_count: Option<u32>,
        format: Option<RasterFileFormat>,
    },
    Skipped(BatchSkipReason, Option<u32>),
    Failed(BatchFailureReason),
}

fn process_pdf(plan: &WorkPlan, source_bytes: &[u8]) -> Produced {
    match compress_standalone_pdf(StandalonePdfRequest {
        source_bytes,
        preset: plan.request_settings.preset,
        jpeg_quality: plan.request_settings.jpeg_quality,
    }) {
        StandalonePdfResult::Compressed(output) => {
            let _optimization = output.optimization;
            Produced::Output {
                bytes: output.bytes,
                status: BatchFileStatus::Compressed,
                original_dimensions: None,
                output_dimensions: None,
                page_count: Some(output.page_count),
                format: None,
            }
        }
        StandalonePdfResult::AlreadyOptimized(output) => {
            let _optimization = output.optimization;
            Produced::Output {
                bytes: output.bytes,
                status: BatchFileStatus::AlreadyOptimized,
                original_dimensions: None,
                output_dimensions: None,
                page_count: Some(output.page_count),
                format: None,
            }
        }
        StandalonePdfResult::Skipped { reason, page_count } => Produced::Skipped(
            match reason {
                PdfSkipReason::Protected => BatchSkipReason::ProtectedPdf,
                PdfSkipReason::DigitallySigned => BatchSkipReason::DigitallySignedPdf,
            },
            page_count,
        ),
        StandalonePdfResult::Failed => Produced::Failed(BatchFailureReason::CompressionFailed),
    }
}

fn process_image(plan: &WorkPlan, source_bytes: &[u8], entry: DecodeEntry<'static>) -> Produced {
    let request = StandaloneImageRequest {
        source_bytes,
        preset: plan.request_settings.preset,
        output_mode: plan.request_settings.image_output_mode,
        jpeg_quality: plan.request_settings.jpeg_quality,
        jpeg_background: plan.request_settings.jpeg_background,
    };
    match compress_standalone_image(entry, request) {
        StandaloneImageResult::Compressed(output) => Produced::Output {
            bytes: output.bytes,
            status: BatchFileStatus::Compressed,
            original_dimensions: Some(output.original_dimensions.into()),
            output_dimensions: Some(output.output_dimensions.into()),
            page_count: None,
            format: Some(output.format),
        },
        StandaloneImageResult::AlreadyOptimized(output) => Produced::Output {
            bytes: output.bytes,
            status: BatchFileStatus::AlreadyOptimized,
            original_dimensions: Some(output.original_dimensions.into()),
            output_dimensions: Some(output.output_dimensions.into()),
            page_count: None,
            format: Some(output.format),
        },
        StandaloneImageResult::Unsupported { reason } => Produced::Skipped(
            match reason {
                UnsupportedImageReason::UnsupportedFormat => BatchSkipReason::UnsupportedFormat,
                UnsupportedImageReason::AnimatedWebP => BatchSkipReason::AnimatedWebP,
            },
            None,
        ),
        StandaloneImageResult::Failed => Produced::Failed(BatchFailureReason::CompressionFailed),
    }
}

fn complete_non_output(plan: WorkPlan, produced: Produced, original_bytes: u64) -> CompletedItem {
    match produced {
        Produced::Skipped(reason, page_count) => CompletedItem {
            result: skipped_result(
                &plan.source_id,
                &plan.source_path,
                reason,
                Some((original_bytes, page_count)),
            ),
            settings: plan.settings,
            owned_output: plan.previous_output,
            record: true,
        },
        Produced::Failed(reason) => failed_item(&plan, Some(original_bytes), reason),
        Produced::Output { .. } => unreachable!(),
    }
}

fn failed_item(
    plan: &WorkPlan,
    original_bytes: Option<u64>,
    reason: BatchFailureReason,
) -> CompletedItem {
    CompletedItem {
        result: BatchFileResult {
            source_id: plan.source_id.clone(),
            source_path: plan.source_path.clone(),
            output_path: plan
                .previous_output
                .as_ref()
                .map(|path| path.to_string_lossy().to_string()),
            status: BatchFileStatus::Failed,
            skip_reason: None,
            failure_reason: Some(reason),
            original_bytes,
            output_bytes: None,
            original_dimensions: None,
            output_dimensions: None,
            page_count: None,
        },
        settings: plan.settings,
        owned_output: plan.previous_output.clone(),
        record: false,
    }
}

pub(super) fn skipped_result(
    source_id: &str,
    source_path: &str,
    reason: BatchSkipReason,
    details: Option<(u64, Option<u32>)>,
) -> BatchFileResult {
    BatchFileResult {
        source_id: source_id.to_string(),
        source_path: source_path.to_string(),
        output_path: None,
        status: BatchFileStatus::Skipped,
        skip_reason: Some(reason),
        failure_reason: None,
        original_bytes: details.map(|(bytes, _)| bytes),
        output_bytes: None,
        original_dimensions: None,
        output_dimensions: None,
        page_count: details.and_then(|(_, pages)| pages),
    }
}
fn output_extension_matches_format(path: &Path, format: RasterFileFormat) -> bool {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    RasterFileFormat::from_extension(&extension) == Some(format)
}
