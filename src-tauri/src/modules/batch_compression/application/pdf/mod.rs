//! Direct PDF compression that preserves the loaded document object graph.

mod validation;

use anyhow::{Context, Result};
use lopdf::{Document, EncryptionState, LoadOptions};

use crate::shared::{
    pdf::metadata::needs_password,
    pdf::optimization::{
        OptimizationOptions, OptimizationSummary, cleanup_document, optimize_standalone_images,
    },
    pdf::signature::contains_digital_signature,
    raster_compression::{
        CompressionPreset, MAX_RASTER_DECODE_BYTES, resolve_page_profile, should_keep_original,
    },
};

use validation::{capture_geometry, validate_serialized_pdf};

/// The extension that names a PDF, on a source and on its output.
pub(crate) const PDF_EXTENSION: &str = "pdf";

/// The largest PDF batch compression reads: over it a file is refused when it is selected. PDFs
/// compressed together share it too, as `run/pdf_memory.rs` says. No other workflow sets a limit on
/// the size of a PDF.
pub(crate) const MAX_PDF_SOURCE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_PDF_DECOMPRESSED_STREAM_BYTES: usize = MAX_RASTER_DECODE_BYTES as usize;

#[derive(Debug)]
pub(crate) struct StandalonePdfRequest<'a> {
    pub source_bytes: &'a [u8],
    pub preset: CompressionPreset,
    pub jpeg_quality: Option<u8>,
}

#[derive(Debug)]
pub(crate) struct StandalonePdfOutput {
    pub bytes: Vec<u8>,
    pub page_count: Option<u32>,
    pub optimization: OptimizationSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PdfSkipReason {
    /// The PDF does not open without a password. Batch compression asks for none, which would stop
    /// a run over many files. The other workflows ask for it, and Create a PDF with a compressing
    /// preset makes a smaller copy.
    Protected,
    DigitallySigned,
}

#[derive(Debug)]
pub(crate) enum StandalonePdfResult {
    Compressed(StandalonePdfOutput),
    AlreadyOptimized(StandalonePdfOutput),
    Skipped {
        reason: PdfSkipReason,
        page_count: Option<u32>,
    },
    Failed,
}

pub(crate) fn compress_standalone_pdf(request: StandalonePdfRequest<'_>) -> StandalonePdfResult {
    compress(request).unwrap_or(StandalonePdfResult::Failed)
}

fn compress(request: StandalonePdfRequest<'_>) -> Result<StandalonePdfResult> {
    validate_source_size(request.source_bytes.len())?;
    let document = load_document(request.source_bytes)?;
    let PdfInspection {
        page_count,
        skip_reason,
    } = inspect_document(&document);
    if let Some(reason) = skip_reason {
        return Ok(StandalonePdfResult::Skipped { reason, page_count });
    }

    let profile = resolve_page_profile(request.preset, request.jpeg_quality);
    anyhow::ensure!(
        profile.target_dpi.is_some(),
        "Original is not a standalone batch compression preset"
    );
    let (candidate, optimization) =
        build_candidate(document, &profile.into(), request.source_bytes.len())?;

    if should_keep_original(request.source_bytes.len(), candidate.len()) {
        return Ok(already_optimized(
            request.source_bytes,
            page_count,
            optimization,
        ));
    }

    Ok(StandalonePdfResult::Compressed(StandalonePdfOutput {
        bytes: candidate,
        page_count,
        optimization,
    }))
}

/// What a PDF tells before it is compressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PdfInspection {
    /// Not known when the PDF does not open.
    pub page_count: Option<u32>,
    pub skip_reason: Option<PdfSkipReason>,
}

/// Inspects a PDF loaded under the limits a run loads it with.
pub(crate) fn inspect_pdf(source_bytes: &[u8]) -> Result<PdfInspection> {
    Ok(inspect_document(&load_document(source_bytes)?))
}

fn inspect_document(document: &Document) -> PdfInspection {
    if needs_password(document) {
        return PdfInspection {
            page_count: None,
            skip_reason: Some(PdfSkipReason::Protected),
        };
    }
    PdfInspection {
        page_count: u32::try_from(document.get_pages().len()).ok(),
        skip_reason: contains_digital_signature(document).then_some(PdfSkipReason::DigitallySigned),
    }
}

fn load_document(source_bytes: &[u8]) -> Result<Document> {
    Document::load_mem_with_options(
        source_bytes,
        LoadOptions::with_max_decompressed_size(MAX_PDF_DECOMPRESSED_STREAM_BYTES),
    )
    .context("failed to load PDF")
}

fn build_candidate(
    mut document: Document,
    options: &OptimizationOptions,
    source_size: usize,
) -> Result<(Vec<u8>, OptimizationSummary)> {
    let geometry = capture_geometry(&document)?;
    let protection = document.encryption_state.clone();
    let optimization = optimize_standalone_images(&mut document, options)?;
    cleanup_document(&mut document);
    document.compress();
    if let Some(protection) = &protection {
        restore_protection(&mut document, protection)?;
    }

    let mut candidate = Vec::with_capacity(source_size);
    document
        .save_to(&mut candidate)
        .context("failed to serialize compressed PDF")?;
    validate_serialized_pdf(
        &candidate,
        &geometry,
        protection.as_ref(),
        MAX_PDF_DECOMPRESSED_STREAM_BYTES,
    )?;
    Ok((candidate, optimization))
}

/// Puts back the passwords and the restrictions the PDF came with. It comes after every change to
/// the objects, whose content is encrypted under the number each one has now.
fn restore_protection(document: &mut Document, protection: &EncryptionState) -> Result<()> {
    document
        .encrypt(protection)
        .context("failed to restore the protection of the PDF")
}

fn already_optimized(
    source_bytes: &[u8],
    page_count: Option<u32>,
    optimization: OptimizationSummary,
) -> StandalonePdfResult {
    StandalonePdfResult::AlreadyOptimized(StandalonePdfOutput {
        bytes: source_bytes.to_vec(),
        page_count,
        optimization,
    })
}

fn validate_source_size(source_size: usize) -> Result<()> {
    validate_source_byte_size(u64::try_from(source_size).unwrap_or(u64::MAX))
}

fn validate_source_byte_size(source_size: u64) -> Result<()> {
    anyhow::ensure!(source_size > 0, "PDF input is empty");
    anyhow::ensure!(
        source_size <= MAX_PDF_SOURCE_BYTES,
        "PDF input exceeds the supported size limit"
    );
    Ok(())
}

#[cfg(test)]
mod tests;
