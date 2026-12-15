//! Batch compression against the real filesystem.

use std::path::Path;
use std::sync::Mutex;

use super::application::{
    inspect_source, BatchFileSystem, OutputCommitMode, PixelDimensions, RasterFileFormat,
    SourceReadError, MAX_PDF_SOURCE_BYTES,
};
use super::infrastructure::NativeBatchFileSystem;

/// The native filesystem, recording how much of a file it was asked to read at most and, when
/// told so, answering that the file is over that limit.
#[derive(Default)]
struct LimitedReads {
    asked_limits: Mutex<Vec<u64>>,
    over_the_limit: bool,
}

impl BatchFileSystem for LimitedReads {
    fn is_directory(&self, path: &Path) -> bool {
        NativeBatchFileSystem.is_directory(path)
    }

    fn exists(&self, path: &Path) -> bool {
        NativeBatchFileSystem.exists(path)
    }

    fn read_prefix(&self, path: &Path, max_bytes: usize) -> anyhow::Result<Vec<u8>> {
        NativeBatchFileSystem.read_prefix(path, max_bytes)
    }

    fn read_limited(&self, path: &Path, max_bytes: u64) -> Result<Vec<u8>, SourceReadError> {
        self.asked_limits
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(max_bytes);
        if self.over_the_limit {
            return Err(SourceReadError::TooLarge);
        }
        NativeBatchFileSystem.read_limited(path, max_bytes)
    }

    fn commit(&self, path: &Path, bytes: &[u8], mode: OutputCommitMode) -> anyhow::Result<()> {
        NativeBatchFileSystem.commit(path, bytes, mode)
    }

    fn remove_owned(&self, path: &Path) -> anyhow::Result<()> {
        NativeBatchFileSystem.remove_owned(path)
    }
}

fn one_page_pdf(directory: &Path) -> anyhow::Result<std::path::PathBuf> {
    use lopdf::{dictionary, Document, Object};

    let mut document = Document::with_version("1.5");
    let pages_id = document.new_object_id();
    let page_id = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
    });
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = document.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    document.trailer.set("Root", catalog_id);
    let path = directory.join("scan.pdf");
    document.save(&path)?;
    Ok(path)
}

#[test]
fn inspection_reports_the_format_an_image_really_holds() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("scan.jpg");
    image::RgbImage::from_pixel(4, 2, image::Rgb([50, 100, 150]))
        .save_with_format(&path, image::ImageFormat::Png)?;

    let source = inspect_source(&NativeBatchFileSystem, path);

    assert_eq!(source.image_format, Some(RasterFileFormat::Png));
    assert_eq!(
        source.original_dimensions,
        Some(PixelDimensions::from((4, 2)))
    );
    assert_eq!(serde_json::to_value(&source)?["imageFormat"], "png");
    Ok(())
}

#[test]
fn inspection_counts_the_pages_of_a_pdf_within_the_size_a_run_reads() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = one_page_pdf(directory.path())?;
    let filesystem = LimitedReads::default();

    let source = inspect_source(&filesystem, path);

    assert_eq!(source.page_count, Some(1));
    assert_eq!(
        *filesystem.asked_limits.lock().expect("asked limits"),
        [MAX_PDF_SOURCE_BYTES]
    );
    Ok(())
}

#[test]
fn a_pdf_over_the_size_limit_is_listed_with_its_size_and_no_page_count() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = one_page_pdf(directory.path())?;
    let size = std::fs::metadata(&path)?.len();
    let filesystem = LimitedReads {
        over_the_limit: true,
        ..LimitedReads::default()
    };

    let source = inspect_source(&filesystem, path);

    assert_eq!(source.page_count, None);
    assert_eq!(source.original_bytes, size);
    Ok(())
}
