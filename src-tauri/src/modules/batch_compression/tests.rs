//! Batch compression against the real filesystem.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lopdf::{Document, EncryptionState, EncryptionVersion, Object, Permissions, dictionary};

use super::application::{
    BatchFailureReason, BatchFileSystem, BatchSkipReason, MAX_PDF_SOURCE_BYTES, OutputCommitMode,
    PickedBatchSource, PixelDimensions, RasterFileFormat, SelectionRefusal, SourceReadError,
    inspect_source,
};
use super::infrastructure::NativeBatchFileSystem;
use crate::shared::raster_compression::test_images;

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

    fn source_size(&self, path: &Path) -> Result<u64, SourceReadError> {
        NativeBatchFileSystem.source_size(path)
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

fn one_page_document() -> Document {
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
    document
}

fn one_page_pdf(directory: &Path) -> anyhow::Result<PathBuf> {
    let path = directory.join("scan.pdf");
    one_page_document().save(&path)?;
    Ok(path)
}

fn signed_pdf() -> anyhow::Result<Vec<u8>> {
    let mut document = one_page_document();
    document.add_object(dictionary! {
        "Type" => "Sig",
        "ByteRange" => vec![0.into(), 10.into(), 20.into(), 30.into()],
        "Contents" => Object::string_literal("signed"),
    });
    let mut bytes = Vec::new();
    document.save_to(&mut bytes)?;
    Ok(bytes)
}

fn protected_pdf(user_password: &str) -> anyhow::Result<Vec<u8>> {
    let mut document = one_page_document();
    let id = Object::string_literal([0x46; 16]);
    document
        .trailer
        .set("ID", Object::Array(vec![id.clone(), id]));
    let encryption = EncryptionState::try_from(EncryptionVersion::V2 {
        document: &document,
        owner_password: "owner",
        user_password,
        key_length: 128,
        permissions: Permissions::PRINTABLE,
    })?;
    document.encrypt(&encryption)?;
    let mut bytes = Vec::new();
    document.save_to(&mut bytes)?;
    Ok(bytes)
}

/// A PNG of more pixels than any image that is decoded, in few bytes.
fn png_with_too_many_pixels() -> anyhow::Result<Vec<u8>> {
    const SIDE: u32 = 16_384;
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, SIDE, SIDE);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::One);
    encoder.set_compression(png::Compression::Fastest);
    encoder
        .write_header()?
        .write_image_data(&vec![0; (SIDE / 8 * SIDE) as usize])?;
    Ok(bytes)
}

fn inspect(name: &str, content: &[u8]) -> anyhow::Result<PickedBatchSource> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(name);
    std::fs::write(&path, content)?;
    Ok(inspect_source(&NativeBatchFileSystem, path))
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
    assert_eq!(source.refusal, None);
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
    assert_eq!(
        source.refusal,
        Some(SelectionRefusal::Failure(
            BatchFailureReason::SourceTooLarge
        ))
    );
    Ok(())
}

#[test]
fn a_file_that_would_have_no_output_is_told_when_it_is_selected() -> anyhow::Result<()> {
    let colors = [[255, 0, 0], [0, 0, 255]];
    let skip = SelectionRefusal::Skip;
    let failure = SelectionRefusal::Failure;
    let cases = [
        (
            "locked.pdf",
            protected_pdf("required")?,
            skip(BatchSkipReason::ProtectedPdf),
        ),
        (
            "signed.pdf",
            signed_pdf()?,
            skip(BatchSkipReason::DigitallySignedPdf),
        ),
        (
            "broken.pdf",
            b"%PDF-1.7\ninvalid".to_vec(),
            failure(BatchFailureReason::SourceUnreadable),
        ),
        (
            "animated.png",
            test_images::animated_png(&colors)?,
            skip(BatchSkipReason::AnimatedImage),
        ),
        (
            "animated.webp",
            test_images::animated_webp(&colors)?,
            skip(BatchSkipReason::AnimatedImage),
        ),
        (
            "really-a-gif.png",
            test_images::animated_gif(&colors)?,
            skip(BatchSkipReason::UnsupportedFormat),
        ),
        (
            "broken.png",
            b"\x89PNG\r\n\x1a\ncorrupt".to_vec(),
            failure(BatchFailureReason::SourceUnreadable),
        ),
        (
            "huge.png",
            png_with_too_many_pixels()?,
            failure(BatchFailureReason::SourceTooLarge),
        ),
    ];

    for (name, content, refusal) in cases {
        let source = inspect(name, &content)?;

        assert_eq!(source.refusal, Some(refusal), "{name}");
        assert_eq!(source.original_bytes, content.len() as u64, "{name}");
    }
    Ok(())
}

#[test]
fn a_file_that_disappeared_is_listed_as_unreadable() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    for name in ["missing.pdf", "missing.png"] {
        let source = inspect_source(&NativeBatchFileSystem, directory.path().join(name));

        assert_eq!(
            source.refusal,
            Some(SelectionRefusal::Failure(
                BatchFailureReason::SourceUnreadable
            )),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn a_pdf_that_needs_a_password_is_listed_without_a_page_count() -> anyhow::Result<()> {
    let locked = inspect("locked.pdf", &protected_pdf("required")?)?;
    let restricted = inspect("restricted.pdf", &protected_pdf("")?)?;

    assert_eq!(locked.page_count, None);
    assert_eq!((restricted.page_count, restricted.refusal), (Some(1), None));
    Ok(())
}

/// The interface writes the limit out in the reason it shows for a PDF that is over it.
#[test]
fn the_texts_name_the_size_limit_of_a_pdf() -> anyhow::Result<()> {
    let limit = format!("{} MB", MAX_PDF_SOURCE_BYTES / (1024 * 1024));
    for messages in [
        include_str!("../../../../src/shared/i18n/messages/en.json"),
        include_str!("../../../../src/shared/i18n/messages/it.json"),
    ] {
        let messages: serde_json::Value = serde_json::from_str(messages)?;
        let text = messages["batch.failure.pdfTooLarge"]
            .as_str()
            .unwrap_or_default();
        assert!(text.contains(&limit), "{text:?} does not name {limit}");
    }
    Ok(())
}
