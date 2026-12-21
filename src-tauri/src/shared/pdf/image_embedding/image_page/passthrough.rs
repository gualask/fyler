//! Sources whose encoded data becomes the image of a page as it is, without a decode.

use super::{EmbeddedImageXObject, ImageExportPreviewLayout, resize_to_target_dpi};
use crate::shared::pdf::image_embedding::{
    ImageEmbeddingOptions, ImageFit, QuarterTurn, SourceImageFormat,
    layout::compute_image_export_layout,
    policy::stays_lossless,
    rotate::rotated_dimensions,
    source_image_format,
    xobject::{ImageColorSpace, ImageData},
};
use crate::shared::raster_compression::{ColorProfile, JpegSource, PngRows};

/// Reads a source as the image of a page, when the page can hold its data as the file does.
///
/// The format comes from the content of the file, whatever its name says. A picture that its
/// metadata turns is not taken: readers of a PDF do not look for that either.
fn read_original(path: &str, optimize: &ImageEmbeddingOptions) -> Option<EmbeddedImageXObject> {
    let read = match source_image_format(path).ok()? {
        SourceImageFormat::Jpeg if optimize.jpeg_quality.is_none() => original_jpeg,
        SourceImageFormat::Png if stays_lossless(SourceImageFormat::Png, optimize.preset) => {
            original_png
        }
        _ => return None,
    };
    read(std::fs::read(path).ok()?)
}

/// Takes a JPEG that PDF readers can decode.
fn original_jpeg(file: Vec<u8>) -> Option<EmbeddedImageXObject> {
    let source = JpegSource::read(&file).ok()?;
    if !source.is_widely_readable() || source.is_turned() {
        return None;
    }
    let (width_px, height_px) = source.dimensions();
    Some(EmbeddedImageXObject {
        width_px,
        height_px,
        color_space: ImageColorSpace::of(source.color())?,
        // Readers of a PDF do not look for the one inside the JPEG.
        color_profile: source.color_profile(),
        data: ImageData::Jpeg(file),
    })
}

/// Takes the rows of a PNG, which a PDF reads the way they are stored.
fn original_png(file: Vec<u8>) -> Option<EmbeddedImageXObject> {
    let rows = PngRows::read(&file)?;
    let profile = ColorProfile::of_png(&file, rows.color);
    EmbeddedImageXObject::from_png_rows(rows, profile)
}

pub(super) fn try_prepare_positioned_original(
    path: &str,
    quarter_turns: QuarterTurn,
    optimize: &ImageEmbeddingOptions,
    draw_width_pt: f64,
    draw_height_pt: f64,
) -> Option<(EmbeddedImageXObject, QuarterTurn)> {
    let xobject = read_original(path, optimize).filter(|xobject| {
        let (width, height) =
            rotated_dimensions(xobject.width_px, xobject.height_px, quarter_turns);
        resize_to_target_dpi(width, height, optimize, draw_width_pt, draw_height_pt).is_none()
    })?;
    Some((xobject, quarter_turns))
}

pub(super) fn try_prepare_original_page(
    path: &str,
    image_fit: ImageFit,
    quarter_turns: QuarterTurn,
    optimize: &ImageEmbeddingOptions,
) -> Option<(ImageExportPreviewLayout, EmbeddedImageXObject)> {
    let xobject = read_original(path, optimize)?;
    let (width, height) = rotated_dimensions(xobject.width_px, xobject.height_px, quarter_turns);
    let layout = compute_image_export_layout(width, height, image_fit);
    resize_to_target_dpi(
        width,
        height,
        optimize,
        layout.draw_width_pt,
        layout.draw_height_pt,
    )
    .is_none()
    .then_some((layout, xobject))
}
