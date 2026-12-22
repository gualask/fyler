use std::collections::HashMap;
use std::sync::Mutex;

use super::export_page_composition;
use crate::modules::page_composition::application::contracts::{
    CompositionLayout, CompositionOutputFormat, CompositionRegions, ExportRegion,
    ImageOptimizationOptions, PageCompositionExportRequest,
};
use crate::modules::page_composition::application::{PageCompositionOutputWriter, ProgressSink};
use crate::modules::sources::{DocKind, ImagePreviewBytes, RegisteredSource, SourceLookup};
use crate::shared::error::AppError;
use crate::shared::operation_progress::OperationProgressEnvelope;
use crate::shared::pdf::image_embedding::QuarterTurn;
use crate::shared::raster_compression::CompressionPreset;

struct Registry(HashMap<String, RegisteredSource>);

impl SourceLookup for Registry {
    fn get(&self, file_id: &str) -> Option<RegisteredSource> {
        self.0.get(file_id).cloned()
    }

    fn get_image_preview(&self, _file_id: &str) -> Option<ImagePreviewBytes> {
        None
    }
}

struct Writer {
    pdf_pages: Mutex<Option<usize>>,
    /// The bytes of every image the written PDF holds.
    pdf_images: Mutex<Vec<Vec<u8>>>,
    bytes: Mutex<Option<Vec<u8>>>,
}

impl Default for Writer {
    fn default() -> Self {
        Self {
            pdf_pages: Mutex::new(None),
            pdf_images: Mutex::new(Vec::new()),
            bytes: Mutex::new(None),
        }
    }
}

impl PageCompositionOutputWriter for Writer {
    fn write_pdf(&self, _output_path: &str, document: &mut lopdf::Document) -> anyhow::Result<()> {
        *self.pdf_pages.lock().unwrap() = Some(document.get_pages().len());
        *self.pdf_images.lock().unwrap() = document
            .objects
            .values()
            .filter_map(|object| object.as_stream().ok())
            .filter(|stream| {
                stream
                    .dict
                    .get(b"Subtype")
                    .and_then(|value| value.as_name())
                    .is_ok_and(|name| name == b"Image")
            })
            .map(|stream| stream.content.clone())
            .collect();
        Ok(())
    }

    fn write_bytes(&self, _output_path: &str, bytes: &[u8]) -> anyhow::Result<()> {
        *self.bytes.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }
}

#[derive(Default)]
struct Sink(Mutex<Vec<OperationProgressEnvelope>>);

impl ProgressSink for Sink {
    fn emit(&self, progress: OperationProgressEnvelope) {
        self.0.lock().unwrap().push(progress);
    }
}

fn registry_with_fixture(label: &str) -> anyhow::Result<(Registry, std::path::PathBuf)> {
    registry_with_image(label, "png")
}

/// Both sides of the composition are the same small image, saved in the format `extension` names.
fn registry_with_image(
    label: &str,
    extension: &str,
) -> anyhow::Result<(Registry, std::path::PathBuf)> {
    let path = std::env::temp_dir().join(format!(
        "fyler-page-composition-{label}-{}.{extension}",
        uuid::Uuid::new_v4()
    ));
    image::RgbImage::from_pixel(640, 480, image::Rgb([60, 90, 120])).save(&path)?;
    let source = RegisteredSource {
        original_path: path.to_string_lossy().to_string(),
        kind: DocKind::Image,
        password: None,
    };
    Ok((
        Registry(HashMap::from([
            ("front".to_string(), source.clone()),
            ("back".to_string(), source),
        ])),
        path,
    ))
}

fn request(
    output_format: CompositionOutputFormat,
    output_path: &str,
) -> PageCompositionExportRequest {
    PageCompositionExportRequest {
        output_path: output_path.to_string(),
        output_format,
        layout: CompositionLayout::A4StackedHalves,
        regions: CompositionRegions {
            top: ExportRegion {
                file_id: "front".to_string(),
                rotation: QuarterTurn::Identity,
            },
            bottom: ExportRegion {
                file_id: "back".to_string(),
                rotation: QuarterTurn::Identity,
            },
        },
        optimization: ImageOptimizationOptions {
            preset: CompressionPreset::Light,
            jpeg_quality: Some(92),
        },
    }
}

#[test]
fn image_combinations_export_exactly_one_page() -> anyhow::Result<()> {
    let (registry, path) = registry_with_fixture("pdf")?;
    let writer = Writer::default();
    let sink = Sink::default();
    let mut request = request(CompositionOutputFormat::Pdf, "/authorized/output.pdf");
    request.regions.bottom.rotation = QuarterTurn::Clockwise90;
    request.optimization.jpeg_quality = None;

    let result = export_page_composition(&sink, &registry, &writer, request)?;

    assert_eq!(result.page_count, 1);
    assert_eq!(*writer.pdf_pages.lock().unwrap(), Some(1));
    let progress = sink.0.lock().unwrap();
    assert_eq!(progress.first().unwrap().operation, "page-composition");
    assert_eq!(progress.last().unwrap().percentage, 100);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn jpeg_export_composes_one_a4_raster() -> anyhow::Result<()> {
    let (registry, path) = registry_with_fixture("jpeg")?;
    let writer = Writer::default();

    export_page_composition(
        &Sink::default(),
        &registry,
        &writer,
        request(CompositionOutputFormat::Jpeg, "/authorized/output.jpg"),
    )?;

    let bytes = writer.bytes.lock().unwrap().clone().expect("JPEG bytes");
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg)?;
    assert_eq!((image.width(), image.height()), (1819, 2572));
    let _ = std::fs::remove_file(path);
    Ok(())
}

/// The images a PDF export holds for a small JPEG on both sides, next to the bytes of that JPEG.
fn exported_jpeg_sides(jpeg_quality: Option<u8>) -> anyhow::Result<(Vec<Vec<u8>>, Vec<u8>)> {
    let (registry, path) = registry_with_image("quality", "jpg")?;
    let original = std::fs::read(&path)?;
    let writer = Writer::default();
    let mut request = request(CompositionOutputFormat::Pdf, "/authorized/output.pdf");
    request.optimization.jpeg_quality = jpeg_quality;

    let result = export_page_composition(&Sink::default(), &registry, &writer, request);
    let _ = std::fs::remove_file(path);
    result?;

    let images = writer.pdf_images.lock().unwrap().clone();
    Ok((images, original))
}

#[test]
fn a_jpeg_that_needs_no_change_stays_as_it_is_when_no_quality_is_asked() -> anyhow::Result<()> {
    let (images, original) = exported_jpeg_sides(None)?;

    assert!(!images.is_empty());
    assert!(images.iter().all(|image| *image == original));
    Ok(())
}

#[test]
fn a_quality_asked_with_the_preset_reencodes_the_jpeg() -> anyhow::Result<()> {
    let (images, original) = exported_jpeg_sides(Some(85))?;

    assert!(!images.is_empty());
    assert!(images.iter().all(|image| *image != original));
    Ok(())
}

/// Exports two different images in both formats after `damage` changed the one on the back, and
/// gives the payload of each failure.
fn failures_after(damage: impl Fn(&std::path::Path)) -> anyhow::Result<Vec<serde_json::Value>> {
    let folder = tempfile::tempdir()?;
    let source = |name: &str| -> anyhow::Result<RegisteredSource> {
        let path = folder.path().join(name);
        let picture = image::RgbImage::from_fn(640, 480, |x, y| image::Rgb([x as u8, y as u8, 90]));
        picture.save(&path)?;
        Ok(RegisteredSource {
            original_path: path.to_string_lossy().to_string(),
            kind: DocKind::Image,
            password: None,
        })
    };
    let registry = Registry(HashMap::from([
        ("front".to_string(), source("front.png")?),
        ("back".to_string(), source("tax-return.png")?),
    ]));
    damage(&folder.path().join("tax-return.png"));

    [CompositionOutputFormat::Pdf, CompositionOutputFormat::Jpeg]
        .into_iter()
        .map(|format| {
            let error = export_page_composition(
                &Sink::default(),
                &registry,
                &Writer::default(),
                request(format, "/authorized/output"),
            )
            .expect_err("the back cannot be read");
            Ok(serde_json::to_value(AppError::from(error))?)
        })
        .collect()
}

#[test]
fn an_original_that_cannot_be_read_any_more_is_told_by_its_id() -> anyhow::Result<()> {
    let moved = failures_after(|path| std::fs::remove_file(path).expect("remove the file"))?;
    // Its header still reads: only the decode finds the damage.
    let damaged = failures_after(|path| {
        let bytes = std::fs::read(path).expect("read the file");
        std::fs::write(path, &bytes[..bytes.len() / 2]).expect("cut the file");
    })?;

    for failure in moved.into_iter().chain(damaged) {
        assert_eq!(
            failure,
            serde_json::json!({
                "code": "source_unreadable",
                "message": "source_unreadable",
                "meta": { "fileId": "back" },
            })
        );
    }
    Ok(())
}
