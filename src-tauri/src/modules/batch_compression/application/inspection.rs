//! What batch compression reads about a file when it is selected.

use std::path::{Path, PathBuf};

use super::contracts::{BatchFailureReason, PixelDimensions, SelectionRefusal};
use super::image::{RASTER_SIGNATURE_BYTES, RasterFileFormat, admit_image};
use super::pdf::{MAX_PDF_SOURCE_BYTES, PDF_EXTENSION, inspect_pdf};
use super::ports::BatchFileSystem;
use super::run::{lowercase_extension, source_raster_format};
use crate::shared::filesystem::file_name;
use crate::shared::raster_compression::{is_image_too_large, read_source_image_header};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PickedBatchSource {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) original_bytes: u64,
    /// The format an image really holds; a run names and encodes its output by it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) image_format: Option<RasterFileFormat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) original_dimensions: Option<PixelDimensions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) page_count: Option<u32>,
    /// Set when the file would have no output: it is listed with this reason and never run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) refusal: Option<SelectionRefusal>,
}

/// Reads what the file list shows for one selected file: its size, the format and dimensions of
/// an image, the page count of a PDF, and why it cannot be compressed when that is known already.
///
/// A run checks its files again, since they can change after they are selected.
pub(crate) fn inspect_source<F: BatchFileSystem>(
    filesystem: &F,
    path: PathBuf,
) -> PickedBatchSource {
    let mut source = PickedBatchSource {
        name: file_name(&path),
        original_bytes: filesystem.source_size(&path).unwrap_or(0),
        image_format: source_raster_format(filesystem, &path),
        original_dimensions: None,
        page_count: None,
        refusal: None,
        path: path.to_string_lossy().to_string(),
    };
    let inspected = if source.image_format.is_some() {
        inspect_image(filesystem, &path, &mut source)
    } else {
        inspect_pdf_source(filesystem, &path, &mut source)
    };
    if let Err(refusal) = inspected {
        source.refusal = Some(refusal);
    }
    source
}

const UNREADABLE: SelectionRefusal =
    SelectionRefusal::Failure(BatchFailureReason::SourceUnreadable);
const TOO_LARGE: SelectionRefusal = SelectionRefusal::Failure(BatchFailureReason::SourceTooLarge);

fn inspect_pdf_source<F: BatchFileSystem>(
    filesystem: &F,
    path: &Path,
    source: &mut PickedBatchSource,
) -> Result<(), SelectionRefusal> {
    let bytes = filesystem
        .read_limited(path, MAX_PDF_SOURCE_BYTES)
        .map_err(|error| SelectionRefusal::Failure(error.into()))?;
    let inspection = inspect_pdf(&bytes).map_err(|_| UNREADABLE)?;
    source.page_count = inspection.page_count;
    match inspection.skip_reason {
        Some(reason) => Err(SelectionRefusal::Skip(reason.into())),
        None => Ok(()),
    }
}

fn inspect_image<F: BatchFileSystem>(
    filesystem: &F,
    path: &Path,
    source: &mut PickedBatchSource,
) -> Result<(), SelectionRefusal> {
    let signature = filesystem
        .read_prefix(path, RASTER_SIGNATURE_BYTES)
        .map_err(|_| UNREADABLE)?;
    let is_animated = |_| {
        let header = read_source_image_header(&path.to_string_lossy())?;
        source.original_dimensions = Some(header.dimensions.into());
        Ok(header.is_animated)
    };
    match admit_image(&signature, is_animated) {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(reason)) => Err(SelectionRefusal::Skip(reason.into())),
        Err(error) if is_image_too_large(&error) => Err(TOO_LARGE),
        Err(_) => Err(UNREADABLE),
    }
}

/// Whether a file has the name of a type batch compression takes. The picker offers only these, a
/// drop can hold any other.
pub(crate) fn is_selectable(path: &Path) -> bool {
    selectable_extensions().contains(&lowercase_extension(path).as_str())
}

/// Whether the frontend will ask for a preview of this file, which then completes its import.
pub(crate) fn requires_image_preview(path: &Path) -> bool {
    RasterFileFormat::from_extension(&lowercase_extension(path)).is_some()
}

/// The extensions the file picker offers: a PDF and every image format a run takes.
pub(crate) fn selectable_extensions() -> Vec<&'static str> {
    std::iter::once(PDF_EXTENSION)
        .chain(RasterFileFormat::all_source_extensions())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{RasterFileFormat, is_selectable, requires_image_preview, selectable_extensions};

    #[test]
    fn the_picker_offers_a_pdf_and_the_image_formats_a_run_takes() {
        assert_eq!(
            selectable_extensions(),
            ["pdf", "jpg", "jpeg", "png", "webp", "bmp"]
        );
    }

    #[test]
    fn every_image_the_picker_offers_is_one_a_run_takes() {
        for extension in selectable_extensions()
            .into_iter()
            .filter(|extension| *extension != "pdf")
        {
            assert!(
                RasterFileFormat::from_extension(extension).is_some(),
                "{extension}"
            );
            assert!(
                requires_image_preview(Path::new(&format!("scan.{extension}"))),
                "{extension}"
            );
        }
    }

    #[test]
    fn formats_a_run_refuses_are_neither_selectable_nor_previewed() {
        for extension in ["gif", "tif", "tiff", "ico"] {
            assert!(!is_selectable(Path::new(&format!("scan.{extension}"))));
            assert!(!requires_image_preview(Path::new(&format!(
                "scan.{extension}"
            ))));
        }
    }

    #[test]
    fn a_dropped_file_is_taken_by_the_type_its_name_says() {
        for taken in ["contract.pdf", "Scan.PDF", "photo.JPEG", "logo.webp"] {
            assert!(is_selectable(Path::new(taken)), "{taken}");
        }
        for foreign in ["notes.txt", "folder", "archive.pdf.zip", ".pdf"] {
            assert!(!is_selectable(Path::new(foreign)), "{foreign}");
        }
    }
}
