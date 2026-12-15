//! What batch compression reads about a file when it is selected.

use super::contracts::PixelDimensions;
use super::image::RasterFileFormat;
use super::pdf::{MAX_PDF_SOURCE_BYTES, PDF_EXTENSION, inspected_page_count};
use super::ports::BatchFileSystem;
use super::run::source_raster_format;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PickedBatchSource {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) original_bytes: u64,
    /// The format an image really holds; a run names and encodes its output by it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) image_format: Option<RasterFileFormat>,
    pub(crate) original_dimensions: Option<PixelDimensions>,
    pub(crate) page_count: Option<u32>,
}

/// Reads what the file list shows for one selected file: its size, the format and dimensions of
/// an image, the page count of a PDF.
pub(crate) fn inspect_source<F: BatchFileSystem>(
    filesystem: &F,
    path: std::path::PathBuf,
) -> PickedBatchSource {
    let original_bytes = std::fs::metadata(&path)
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let image_format = source_raster_format(filesystem, &path);
    let original_dimensions = image_format.and_then(|_| {
        crate::shared::raster_compression::source_image_dimensions(path.to_string_lossy().as_ref())
            .ok()
            .map(PixelDimensions::from)
    });
    let page_count = (extension == PDF_EXTENSION)
        .then(|| filesystem.read_limited(&path, MAX_PDF_SOURCE_BYTES).ok())
        .flatten()
        .and_then(|bytes| inspected_page_count(&bytes));
    PickedBatchSource {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        original_bytes,
        image_format,
        original_dimensions,
        page_count,
        path: path.to_string_lossy().to_string(),
    }
}

/// Whether the frontend will ask for a preview of this file, which then completes its import.
pub(crate) fn requires_image_preview(path: &std::path::Path) -> bool {
    path.extension()
        .map(|value| value.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|extension| RasterFileFormat::from_extension(&extension).is_some())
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

    use super::{RasterFileFormat, requires_image_preview, selectable_extensions};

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
    fn formats_a_run_refuses_are_neither_offered_nor_previewed() {
        for extension in ["gif", "tif", "tiff", "ico"] {
            assert!(!selectable_extensions().contains(&extension), "{extension}");
            assert_eq!(RasterFileFormat::from_extension(extension), None);
            assert!(!requires_image_preview(Path::new(&format!(
                "scan.{extension}"
            ))));
        }
    }
}
