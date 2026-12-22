use anyhow::Context;
use lopdf::Document as PdfDoc;

use super::progress::{emit_merge_progress_if_advanced, emit_progress};
use super::source_cache::{
    PdfSourceCache, SourceCache, build_last_use_index, export_item_file_id,
    is_last_reference_to_source, load_cached_pdf_source, resolve_cached_source,
    unreadable_source_error,
};
use super::{ExportItem, FileEdits, ImageFit, MergeRequest, OptimizeOptions, ProgressSink};

use crate::modules::sources::{DocKind, RegisteredSource, SourceLookup};
use crate::shared::error::{UserFacingError, UserFacingErrorCode};
use crate::shared::pdf::composition::PdfComposer;
use crate::shared::pdf::image_embedding::{
    ImageEmbeddingOptions, ImageFit as CapabilityImageFit, ImagePage, QuarterTurn,
    prepare_image_page,
};
use crate::shared::raster_compression::{
    prepare_ahead, resolve_page_profile, unreadable_source_path,
};

fn image_fit_for_capability(image_fit: ImageFit) -> CapabilityImageFit {
    match image_fit {
        ImageFit::Fit => CapabilityImageFit::Fit,
        ImageFit::Contain => CapabilityImageFit::Contain,
        ImageFit::Cover => CapabilityImageFit::Cover,
    }
}

fn image_embedding_options(options: &OptimizeOptions) -> ImageEmbeddingOptions {
    resolve_page_profile(options.preset, options.jpeg_quality).into()
}

fn quarter_turns_for_pdf_page(edits: Option<&FileEdits>, page_num: u32) -> QuarterTurn {
    edits
        .and_then(|value| value.page_rotations.get(&page_num).copied())
        .unwrap_or_default()
}

fn quarter_turn_for_image(edits: Option<&FileEdits>) -> QuarterTurn {
    edits.map(|value| value.image_rotation).unwrap_or_default()
}

fn invalid_export_item_kind_error(
    file_id: &str,
    expected: DocKind,
    actual: DocKind,
) -> anyhow::Error {
    anyhow::Error::new(UserFacingError::with_meta(
        UserFacingErrorCode::InvalidExportItemKind,
        serde_json::json!({
            "fileId": file_id,
            "expected": expected.as_str(),
            "actual": actual.as_str()
        }),
    ))
}

fn validate_source_kind(
    source: &RegisteredSource,
    file_id: &str,
    expected: DocKind,
) -> anyhow::Result<()> {
    if source.kind == expected {
        return Ok(());
    }

    Err(invalid_export_item_kind_error(
        file_id,
        expected,
        source.kind,
    ))
}

/// The document of an export, before its images are optimized.
#[derive(Debug)]
pub(super) struct ComposedDocument {
    pub(super) document: PdfDoc,
    /// Whether some of its pages come from a digitally signed PDF: the signatures do not hold here.
    pub(super) has_signed_sources: bool,
}

/// Adds a page of a PDF source, and says whether that PDF is digitally signed.
fn append_pdf_export_item(
    composer: &mut PdfComposer,
    pdf_cache: &mut PdfSourceCache,
    source: &RegisteredSource,
    file_id: &str,
    page_num: u32,
    edits: Option<&FileEdits>,
) -> anyhow::Result<bool> {
    let entry = load_cached_pdf_source(pdf_cache, file_id, source)?;
    composer.push_pdf_page(
        &entry.doc,
        &mut entry.memo,
        page_num,
        quarter_turns_for_pdf_page(edits, page_num),
    )?;
    Ok(entry.is_signed)
}

/// Looks up the source of every page, so that a page without a usable one fails the export before
/// any work starts.
fn resolve_sources<'a, R: SourceLookup>(
    registry: &R,
    pages: &'a [ExportItem],
) -> anyhow::Result<SourceCache<'a>> {
    let mut sources = SourceCache::new();
    for page in pages {
        let file_id = export_item_file_id(page);
        let expected = match page {
            ExportItem::Pdf { .. } => DocKind::Pdf,
            ExportItem::Image { .. } => DocKind::Image,
        };
        let source = resolve_cached_source(&mut sources, registry, file_id)?;
        validate_source_kind(source, file_id, expected)?;
    }
    Ok(sources)
}

/// Composes the pages of an export in order, while the images they show are prepared ahead.
pub(super) fn compose_document<R: SourceLookup, S: ProgressSink + ?Sized>(
    sink: &S,
    registry: &R,
    req: &MergeRequest,
) -> anyhow::Result<ComposedDocument> {
    emit_progress(sink, "preparing-documents", 0);
    let sources = resolve_sources(registry, &req.pages)?;
    let image_fit = image_fit_for_capability(req.image_fit);
    let image_options = image_embedding_options(&req.optimize);
    let image_file_ids: Vec<_> = req
        .pages
        .iter()
        .filter(|page| matches!(page, ExportItem::Image { .. }))
        .map(export_item_file_id)
        .collect();

    prepare_ahead(
        &image_file_ids,
        |&file_id| {
            prepare_image_page(
                &sources[file_id].original_path,
                image_fit,
                quarter_turn_for_image(req.edits.get(file_id)),
                &image_options,
            )
            .map_err(|error| match unreadable_source_path(&error) {
                Some(_) => unreadable_source_error(file_id),
                None => error.context("prepare image page"),
            })
        },
        |image_pages| compose_pages(sink, req, &sources, image_pages),
    )
}

fn compose_pages<S: ProgressSink + ?Sized>(
    sink: &S,
    req: &MergeRequest,
    sources: &SourceCache<'_>,
    mut image_pages: impl Iterator<Item = anyhow::Result<ImagePage>>,
) -> anyhow::Result<ComposedDocument> {
    let mut pdf_cache = PdfSourceCache::new();
    let last_use_index_by_file_id = build_last_use_index(&req.pages);
    let mut composer = PdfComposer::new();
    let mut has_signed_sources = false;
    let mut last_merge_progress = 5;

    emit_progress(sink, "merging-pages", 5);
    for (index, page) in req.pages.iter().enumerate() {
        match page {
            ExportItem::Image { .. } => {
                let image_page = image_pages
                    .next()
                    .context("missing prepared image page")??;
                composer.push_image_page(image_page);
            }
            ExportItem::Pdf { file_id, page_num } => {
                has_signed_sources |= append_pdf_export_item(
                    &mut composer,
                    &mut pdf_cache,
                    &sources[file_id.as_str()],
                    file_id,
                    *page_num,
                    req.edits.get(file_id),
                )?;
            }
        };

        // Evict per-source cached PDFs once we've appended their last referenced page.
        // This keeps memory usage bounded even if users export very large compositions.
        let file_id = export_item_file_id(page);
        if is_last_reference_to_source(&last_use_index_by_file_id, file_id, index) {
            pdf_cache.remove(file_id);
        }

        emit_merge_progress_if_advanced(sink, index + 1, req.pages.len(), &mut last_merge_progress);
    }

    Ok(ComposedDocument {
        document: composer.finish()?,
        has_signed_sources,
    })
}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::{compose_document, invalid_export_item_kind_error, validate_source_kind};
    use crate::modules::merge::application::{
        ExportItem, ImageFit, MergeRequest, OptimizeOptions, ProgressSink,
    };
    use crate::modules::sources::{DocKind, ImagePreviewBytes, RegisteredSource, SourceLookup};
    use crate::shared::operation_progress::OperationProgressEnvelope;
    use crate::shared::raster_compression::CompressionPreset;

    struct OneImage(RegisteredSource);

    impl SourceLookup for OneImage {
        fn get(&self, _file_id: &str) -> Option<RegisteredSource> {
            Some(self.0.clone())
        }

        fn get_image_preview(&self, _file_id: &str) -> Option<ImagePreviewBytes> {
            None
        }
    }

    struct NoProgress;

    impl ProgressSink for NoProgress {
        fn emit(&self, _progress: OperationProgressEnvelope) {}
    }

    /// The bytes of the image a one-page export holds, for a small JPEG exported with `optimize`,
    /// next to the bytes of that JPEG.
    fn exported_jpeg_page(optimize: OptimizeOptions) -> anyhow::Result<(Vec<u8>, Vec<u8>)> {
        let path = std::env::temp_dir().join(format!("fyler-merge-{}.jpg", uuid::Uuid::new_v4()));
        image::RgbImage::from_pixel(600, 400, image::Rgb([96, 132, 184])).save(&path)?;
        let original = std::fs::read(&path)?;
        let registry = OneImage(RegisteredSource {
            original_path: path.to_string_lossy().to_string(),
            kind: DocKind::Image,
            password: None,
        });
        let request = MergeRequest {
            pages: vec![ExportItem::Image {
                file_id: "image".to_string(),
            }],
            edits: Default::default(),
            output_path: "/authorized/output.pdf".to_string(),
            image_fit: ImageFit::Contain,
            optimize,
        };

        let document = compose_document(&NoProgress, &registry, &request);
        let _ = std::fs::remove_file(path);
        let embedded = document?
            .document
            .objects
            .values()
            .filter_map(|object| object.as_stream().ok())
            .find(|stream| {
                stream
                    .dict
                    .get(b"Subtype")
                    .and_then(|value| value.as_name())
                    .is_ok_and(|name| name == b"Image")
            })
            .map(|stream| stream.content.clone())
            .expect("the page holds one image");
        Ok((embedded, original))
    }

    #[test]
    fn a_preset_alone_keeps_a_jpeg_that_needs_no_change_as_it_is() -> anyhow::Result<()> {
        let (embedded, original) = exported_jpeg_page(OptimizeOptions {
            preset: CompressionPreset::Light,
            jpeg_quality: None,
        })?;

        assert_eq!(embedded, original);
        Ok(())
    }

    #[test]
    fn a_quality_chosen_with_a_preset_reencodes_a_jpeg_page() -> anyhow::Result<()> {
        let (embedded, original) = exported_jpeg_page(OptimizeOptions {
            preset: CompressionPreset::Light,
            jpeg_quality: Some(85),
        })?;

        assert_ne!(embedded, original);
        Ok(())
    }

    /// Images of different sizes, `wide-<width>`, next to a PDF of several pages.
    struct ImagesAndPdf(std::path::PathBuf);

    impl SourceLookup for ImagesAndPdf {
        fn get(&self, file_id: &str) -> Option<RegisteredSource> {
            let (path, kind) = if file_id == "pdf" {
                let sample = "../src/dev/assets/sample-document.pdf";
                let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
                (root.join(sample), DocKind::Pdf)
            } else {
                (self.0.join(format!("{file_id}.png")), DocKind::Image)
            };
            Some(RegisteredSource {
                original_path: path.to_string_lossy().to_string(),
                kind,
                password: None,
            })
        }

        fn get_image_preview(&self, _file_id: &str) -> Option<ImagePreviewBytes> {
            None
        }
    }

    #[test]
    fn pages_keep_the_requested_order_whatever_their_images_cost() -> anyhow::Result<()> {
        /// The width of the image on the first page of the sample PDF.
        const PDF_PAGE: u32 = 2160;
        // The first images are the largest: they are the last ones ready.
        let order = [1600, 800, PDF_PAGE, 400, 80, PDF_PAGE, 800, 40];
        let folder = tempfile::tempdir()?;
        for width in order.into_iter().filter(|&width| width != PDF_PAGE) {
            image::RgbaImage::new(width, 1200)
                .save(folder.path().join(format!("wide-{width}.png")))?;
        }
        let request = MergeRequest {
            pages: order
                .iter()
                .map(|&width| match width {
                    PDF_PAGE => ExportItem::Pdf {
                        file_id: "pdf".to_string(),
                        page_num: 1,
                    },
                    width => ExportItem::Image {
                        file_id: format!("wide-{width}"),
                    },
                })
                .collect(),
            edits: Default::default(),
            output_path: "/authorized/output.pdf".to_string(),
            image_fit: ImageFit::Fit,
            optimize: OptimizeOptions {
                preset: CompressionPreset::Original,
                jpeg_quality: None,
            },
        };

        let registry = ImagesAndPdf(folder.path().to_path_buf());
        let document = compose_document(&NoProgress, &registry, &request)?.document;

        let image_widths = document
            .get_pages()
            .values()
            .map(|page| {
                let images = document.get_page_images(*page)?;
                Ok(u32::try_from(images.first().context("no image")?.width)?)
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        assert_eq!(image_widths, order);
        Ok(())
    }

    #[test]
    fn source_kind_error_keeps_file_and_expected_actual_metadata() {
        let source = RegisteredSource {
            original_path: "/tmp/source.pdf".to_string(),
            kind: DocKind::Pdf,
            password: None,
        };

        let error = validate_source_kind(&source, "source-1", DocKind::Image)
            .expect_err("a PDF cannot be exported as an image");
        let user = error
            .downcast_ref::<crate::shared::error::UserFacingError>()
            .expect("source kind errors should be user-facing");

        assert_eq!(
            user.code,
            crate::shared::error::UserFacingErrorCode::InvalidExportItemKind
        );
        assert_eq!(
            user.meta.as_ref().expect("source kind metadata"),
            &serde_json::json!({
                "fileId": "source-1",
                "expected": "image",
                "actual": "pdf"
            })
        );
    }

    #[test]
    fn invalid_source_kind_error_builder_matches_validation_payload() {
        let error = invalid_export_item_kind_error("source-2", DocKind::Pdf, DocKind::Image);
        let user = error
            .downcast_ref::<crate::shared::error::UserFacingError>()
            .expect("source kind errors should be user-facing");

        assert_eq!(
            user.meta.as_ref().expect("source kind metadata"),
            &serde_json::json!({
                "fileId": "source-2",
                "expected": "pdf",
                "actual": "image"
            })
        );
    }
}
