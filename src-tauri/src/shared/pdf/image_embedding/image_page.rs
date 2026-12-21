use anyhow::Result;
use lopdf::{Dictionary, Document as PdfDoc, Object, ObjectId};

use super::encode::prepare_pdf_image;
use super::layout::{ImageExportPreviewLayout, compute_image_export_layout};
use super::page_content::{PdfRect, add_page, draw_image};
use super::policy::decide_image_embed;
use super::xobject::{EmbeddedImageXObject, PreparedImage};
use super::{DocumentProfiles, ImageEmbeddingOptions, ImageFit, QuarterTurn};
use crate::shared::raster_compression::with_source_image;

mod passthrough;
use passthrough::{try_prepare_original_page, try_prepare_positioned_original};

const IMAGE_NAME: &str = "Im0";

fn build_image_content_stream(
    layout: ImageExportPreviewLayout,
    quarter_turns: QuarterTurn,
) -> String {
    let rect = PdfRect {
        x: layout.draw_x_pt,
        y: layout.draw_y_pt,
        width: layout.draw_width_pt,
        height: layout.draw_height_pt,
    };
    let image = draw_image(IMAGE_NAME, rect, quarter_turns);
    let (width, height) = (layout.page_width_pt, layout.page_height_pt);

    if layout.clip_to_page {
        format!("q 0 0 {width} {height} re W n {image} Q\n")
    } else if layout.fill_background {
        format!("1 g 0 0 {width} {height} re f q {image} Q\n")
    } else {
        format!("q {image} Q\n")
    }
}

/// A page that shows one image, ready to enter a document.
pub(crate) struct ImagePage {
    layout: ImageExportPreviewLayout,
    /// The turn left to the page, when the pixels keep the one they have in the source.
    quarter_turns: QuarterTurn,
    image: PreparedImage,
}

/// Prepares an image file as the only content of a page.
///
/// The image is read from disk, turned, and embedded the way `optimize` asks for.
pub(crate) fn prepare_image_page(
    path: &str,
    image_fit: ImageFit,
    quarter_turns: QuarterTurn,
    optimize: &ImageEmbeddingOptions,
) -> Result<ImagePage> {
    if let Some((layout, original)) =
        try_prepare_original_page(path, image_fit, quarter_turns, optimize)
    {
        return Ok(ImagePage {
            layout,
            quarter_turns,
            image: original.prepare()?,
        });
    }

    let page_layout = |width, height| compute_image_export_layout(width, height, image_fit);
    let (image, (width, height)) =
        prepare_decoded_image(path, quarter_turns, optimize, |width, height| {
            let layout = page_layout(width, height);
            (layout.draw_width_pt, layout.draw_height_pt)
        })?;
    Ok(ImagePage {
        layout: page_layout(width, height),
        quarter_turns: QuarterTurn::Identity,
        image: image.prepare()?,
    })
}

/// Decodes an image and prepares it upright, along with the size of the turned source.
///
/// `drawn_size_pt` gives, for that size, the one the page draws the image at.
fn prepare_decoded_image(
    path: &str,
    quarter_turns: QuarterTurn,
    optimize: &ImageEmbeddingOptions,
    drawn_size_pt: impl Fn(u32, u32) -> (f64, f64),
) -> Result<(EmbeddedImageXObject, (u32, u32))> {
    let resize_to = |width, height| {
        let (draw_width_pt, draw_height_pt) = drawn_size_pt(width, height);
        resize_to_target_dpi(width, height, optimize, draw_width_pt, draw_height_pt)
    };
    with_source_image(
        path,
        |width, height| {
            let (width, height) = quarter_turns.rotated_dimensions(width, height);
            let (width, height) = resize_to(width, height)?;
            Some(quarter_turns.rotated_dimensions(width, height))
        },
        |image, descriptor| {
            let (width, height) =
                quarter_turns.rotated_dimensions(descriptor.width, descriptor.height);
            let prepared = prepare_pdf_image(
                quarter_turns.rotate_image(image),
                decide_image_embed(&descriptor, optimize),
                resize_to(width, height),
                descriptor.color_profile,
            )?;
            Ok((prepared, (width, height)))
        },
    )
}

/// Adds a prepared page and its image to a document.
pub(crate) fn append_image_page(
    doc: &mut PdfDoc,
    profiles: &mut DocumentProfiles,
    page: ImagePage,
) -> ObjectId {
    let (width, height) = (page.layout.page_width_pt, page.layout.page_height_pt);
    let media_box = [0, 0, width as i64, height as i64].map(Object::Integer);
    let content = build_image_content_stream(page.layout, page.quarter_turns);

    let image_id = page.image.add_to(doc, profiles);
    let mut xobjects = Dictionary::new();
    xobjects.set(IMAGE_NAME, Object::Reference(image_id));
    add_page(doc, media_box, xobjects, content)
}

/// Prepares one image for placement on an existing PDF page.
///
/// A source whose data a PDF can hold as it is keeps it, and returns the requested rotation so the
/// caller can express it in the PDF transform matrix. Any other is decoded, rotated, and prepared
/// as an upright XObject through the same safety and encoding policy used by image-page export.
pub(super) fn prepare_positioned_image(
    path: &str,
    quarter_turns: QuarterTurn,
    optimize: &ImageEmbeddingOptions,
    draw_width_pt: f64,
    draw_height_pt: f64,
) -> Result<(EmbeddedImageXObject, QuarterTurn)> {
    if let Some(positioned) = try_prepare_positioned_original(
        path,
        quarter_turns,
        optimize,
        draw_width_pt,
        draw_height_pt,
    ) {
        return Ok(positioned);
    }

    let (image, _) = prepare_decoded_image(path, quarter_turns, optimize, |_, _| {
        (draw_width_pt, draw_height_pt)
    })?;
    Ok((image, QuarterTurn::Identity))
}

/// The size that gives the drawn image the resolution asked for, when that makes it smaller.
fn resize_to_target_dpi(
    source_width_px: u32,
    source_height_px: u32,
    optimize: &ImageEmbeddingOptions,
    draw_width_pt: f64,
    draw_height_pt: f64,
) -> Option<(u32, u32)> {
    let target_dpi = optimize.target_dpi?;
    let desired_width = ((draw_width_pt / 72.0) * f64::from(target_dpi)).round() as i64;
    let desired_height = ((draw_height_pt / 72.0) * f64::from(target_dpi)).round() as i64;
    if desired_width <= 0 || desired_height <= 0 {
        return None;
    }

    let width = desired_width as u32;
    let height = desired_height as u32;

    let is_smaller = width <= source_width_px
        && height <= source_height_px
        && (width, height) != (source_width_px, source_height_px);
    is_smaller.then_some((width, height))
}
