use std::collections::HashMap;

use lopdf::dictionary;

use super::{
    OutputWriter, export_pdf, optimization_options, should_optimize_images, validate_export_request,
};
use crate::modules::merge::application::progress::merge_pages_progress;
use crate::modules::merge::application::{
    ExportItem, ImageFit, MergeRequest, MergeResult, OptimizeOptions, ProgressSink,
};
use crate::modules::sources::{DocKind, ImagePreviewBytes, RegisteredSource, SourceLookup};
use crate::shared::error::{AppError, UserFacingError, UserFacingErrorCode};
use crate::shared::operation_progress::OperationProgressEnvelope;
use crate::shared::raster_compression::CompressionPreset;

#[test]
fn merge_pages_progress_spans_the_full_merge_range() {
    assert_eq!(merge_pages_progress(0, 5), 5);
    assert_eq!(merge_pages_progress(1, 5), 16);
    assert_eq!(merge_pages_progress(3, 5), 38);
    assert_eq!(merge_pages_progress(5, 5), 60);
}

#[test]
fn merge_pages_progress_clamps_empty_and_overflow_inputs() {
    assert_eq!(merge_pages_progress(0, 0), 5);
    assert_eq!(merge_pages_progress(1, 0), 60);
    assert_eq!(merge_pages_progress(8, 3), 60);
}

#[test]
fn should_optimize_images_requires_pdf_sources_and_a_compressing_preset() {
    let work_options = OptimizeOptions {
        preset: CompressionPreset::Light,
        jpeg_quality: None,
    };
    let no_work_options = OptimizeOptions {
        preset: CompressionPreset::Original,
        jpeg_quality: None,
    };

    assert!(!should_optimize_images(
        &[ExportItem::Image {
            file_id: "image-1".to_string(),
        }],
        &work_options,
    ));
    assert!(!should_optimize_images(
        &[ExportItem::Pdf {
            file_id: "pdf-1".to_string(),
            page_num: 1,
        }],
        &no_work_options,
    ));
    assert!(should_optimize_images(
        &[ExportItem::Pdf {
            file_id: "pdf-1".to_string(),
            page_num: 1,
        }],
        &work_options,
    ));
}

#[test]
fn a_quality_chosen_with_a_preset_reaches_the_images_inside_pdf_pages() {
    let resolved = optimization_options(&OptimizeOptions {
        preset: CompressionPreset::Balanced,
        jpeg_quality: Some(70),
    });

    assert_eq!(resolved.jpeg_quality, Some(70));
    assert_eq!(resolved.target_dpi, Some(170));
}

#[test]
fn a_preset_alone_leaves_the_quality_of_pdf_page_images_automatic() {
    let resolved = optimization_options(&OptimizeOptions {
        preset: CompressionPreset::Balanced,
        jpeg_quality: None,
    });

    assert_eq!(resolved.jpeg_quality, None);
    assert_eq!(resolved.target_dpi, Some(170));
}

#[test]
fn validate_export_request_rejects_empty_requests() {
    let err = match validate_export_request(&merge_request(vec![])) {
        Ok(_) => panic!("empty export should fail before composition"),
        Err(err) => err,
    };

    let user = err
        .downcast_ref::<UserFacingError>()
        .expect("expected a user-facing error");
    assert_eq!(user.code, UserFacingErrorCode::NoDocumentsToMerge);
}

fn merge_request(pages: Vec<ExportItem>) -> MergeRequest {
    MergeRequest {
        pages,
        edits: HashMap::new(),
        output_path: "/tmp/fyler-test-output.pdf".to_string(),
        image_fit: ImageFit::Fit,
        optimize: OptimizeOptions {
            preset: CompressionPreset::Light,
            jpeg_quality: None,
        },
    }
}

/// The files of a folder: the ID of a source is the name of its file.
struct Folder(tempfile::TempDir);

impl SourceLookup for Folder {
    fn get(&self, file_id: &str) -> Option<RegisteredSource> {
        let kind = match file_id.ends_with(".pdf") {
            true => DocKind::Pdf,
            false => DocKind::Image,
        };
        Some(RegisteredSource {
            original_path: self.0.path().join(file_id).to_string_lossy().to_string(),
            kind,
            password: None,
        })
    }

    fn get_image_preview(&self, _file_id: &str) -> Option<ImagePreviewBytes> {
        None
    }
}

struct NoProgress;

impl ProgressSink for NoProgress {
    fn emit(&self, _progress: OperationProgressEnvelope) {}
}

struct NoOutput;

impl OutputWriter for NoOutput {
    fn write(&self, _output_path: &str, _document: &mut lopdf::Document) -> anyhow::Result<()> {
        Ok(())
    }
}

impl Folder {
    /// A PDF of one page, `scan.pdf`, one that is also signed, `signed.pdf`, and `photo.png`.
    fn with_samples() -> anyhow::Result<Self> {
        let folder = Self(tempfile::tempdir()?);
        let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/dev/assets/sample-document.pdf");
        let mut document = lopdf::Document::load(sample)?;
        document.save(folder.0.path().join("scan.pdf"))?;
        document.add_object(dictionary! {
            "Type" => "Sig",
            "ByteRange" => vec![0.into(), 10.into(), 20.into(), 30.into()],
            "Contents" => lopdf::Object::string_literal("signature"),
        });
        document.save(folder.0.path().join("signed.pdf"))?;
        image::RgbImage::from_fn(640, 480, |x, y| image::Rgb([x as u8, y as u8, 90]))
            .save(folder.0.path().join("photo.png"))?;
        Ok(folder)
    }

    fn export(&self, file_ids: &[&str]) -> anyhow::Result<MergeResult> {
        let pages = file_ids
            .iter()
            .map(|&file_id| match file_id.ends_with(".pdf") {
                true => ExportItem::Pdf {
                    file_id: file_id.to_string(),
                    page_num: 1,
                },
                false => ExportItem::Image {
                    file_id: file_id.to_string(),
                },
            })
            .collect();
        export_pdf(&NoProgress, self, &NoOutput, merge_request(pages))
    }
}

#[test]
fn an_export_tells_when_it_used_a_signed_pdf() -> anyhow::Result<()> {
    let folder = Folder::with_samples()?;

    assert!(
        !folder
            .export(&["scan.pdf", "photo.png"])?
            .has_signed_sources
    );
    // Also when the signed one is not the last that was read.
    let result = folder.export(&["signed.pdf", "scan.pdf", "photo.png"])?;
    assert!(result.has_signed_sources);
    assert_eq!(
        serde_json::to_value(result)?,
        serde_json::json!({ "optimizationFailedCount": 0, "hasSignedSources": true })
    );
    Ok(())
}

#[test]
fn an_original_that_cannot_be_read_any_more_is_told_by_its_id() -> anyhow::Result<()> {
    type Damage = fn(&std::path::Path);
    let moved: Damage = |path| std::fs::remove_file(path).expect("remove the file");
    let damaged: Damage = |path| {
        let bytes = std::fs::read(path).expect("read the file");
        std::fs::write(path, &bytes[..bytes.len() / 2]).expect("cut the file");
    };
    fn encrypt(path: &std::path::Path) -> lopdf::Document {
        let mut document = lopdf::Document::load(path).expect("open the file");
        let version = lopdf::EncryptionVersion::V2 {
            document: &document,
            owner_password: "owner",
            user_password: "user",
            key_length: 128,
            permissions: lopdf::Permissions::all(),
        };
        let state = lopdf::EncryptionState::try_from(version).expect("prepare the encryption");
        document.encrypt(&state).expect("encrypt the document");
        document
    }
    let locked: Damage = |path| {
        encrypt(path).save(path).expect("save the file");
    };
    let locked_by_its_trailer: Damage = |path| {
        let mut document = encrypt(path);
        let entry = document.trailer.get(b"Encrypt").expect("an entry");
        let id = entry.as_reference().expect("a reference");
        let protection = document.objects.remove(&id).expect("its dictionary");
        document.trailer.set("Encrypt", protection);
        document.save(path).expect("save the file");
    };

    for (file_id, change) in [
        ("scan.pdf", moved),
        ("scan.pdf", damaged),
        ("scan.pdf", locked),
        ("scan.pdf", locked_by_its_trailer),
        ("photo.png", moved),
        ("photo.png", damaged),
    ] {
        let folder = Folder::with_samples()?;
        change(&folder.0.path().join(file_id));
        let Err(error) = folder.export(&["signed.pdf", file_id]) else {
            panic!("{file_id} cannot be read");
        };

        assert_eq!(
            serde_json::to_value(AppError::from(error))?,
            serde_json::json!({
                "code": "source_unreadable",
                "message": "source_unreadable",
                "meta": { "fileId": file_id },
            })
        );
    }
    Ok(())
}
