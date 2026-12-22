//! Sources whose encoded data becomes the image of a page as it is.

use image::ImageFormat;

use super::{EmbeddedImageXObject, resize_to_target_dpi};
use crate::shared::pdf::image_embedding::{
    ImageEmbeddingOptions, QuarterTurn,
    policy::stays_lossless,
    xobject::{ImageColorSpace, ImageData},
};
use crate::shared::raster_compression::{
    JpegSource, PngRows, SourceImageFormat, enter_image_decode, source_image_format,
    with_source_image_bytes,
};

/// Reads a source as the image of a page, when the page can hold its data as the file does. The
/// size of the turned source comes along.
///
/// The format comes from the content of the file, whatever its name says. A picture that its
/// metadata turns is not taken: readers of a PDF do not look for that either. Nor is one that the
/// size `drawn_size_pt` gives would reduce.
pub(super) fn read_original(
    path: &str,
    quarter_turns: QuarterTurn,
    optimize: &ImageEmbeddingOptions,
    drawn_size_pt: impl Fn(u32, u32) -> (f64, f64),
) -> Option<(EmbeddedImageXObject, (u32, u32))> {
    let keeps_size = |width, height| {
        let (width, height) = quarter_turns.rotated_dimensions(width, height);
        let (draw_width_pt, draw_height_pt) = drawn_size_pt(width, height);
        resize_to_target_dpi(width, height, optimize, draw_width_pt, draw_height_pt).is_none()
    };
    let image = match source_image_format(path).ok()? {
        SourceImageFormat::Jpeg if optimize.jpeg_quality.is_none() => {
            original_jpeg(path).filter(|image| keeps_size(image.width_px, image.height_px))
        }
        SourceImageFormat::Png if stays_lossless(SourceImageFormat::Png, optimize.preset) => {
            original_png(path, keeps_size)
        }
        _ => None,
    }?;
    let turned_size = quarter_turns.rotated_dimensions(image.width_px, image.height_px);
    Some((image, turned_size))
}

/// Takes a JPEG that PDF readers can decode.
fn original_jpeg(path: &str) -> Option<EmbeddedImageXObject> {
    let file = std::fs::read(path).ok()?;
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

/// Takes the rows of a PNG, which a PDF reads the way they are stored, unless the file hardly
/// compressed them.
fn original_png(
    path: &str,
    keeps_size: impl FnOnce(u32, u32) -> bool,
) -> Option<EmbeddedImageXObject> {
    let entry = enter_image_decode();
    let file = std::fs::read(path).ok()?;
    let rows = PngRows::read(&file)?;
    if rows.are_loosely_packed() || !keeps_size(rows.width, rows.height) {
        return None;
    }
    // Decoded only to know that the rows are sound: a damaged file is left to the decode of every
    // other source, which reports it.
    let profile = with_source_image_bytes(
        entry,
        &file,
        ImageFormat::Png,
        |_, _| None,
        |_, source| Ok(source.stored_profile),
    )
    .ok()?;
    EmbeddedImageXObject::from_png_rows(rows, profile)
}
