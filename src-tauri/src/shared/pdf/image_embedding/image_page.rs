use anyhow::Result;
use lopdf::{Dictionary, Document as PdfDoc, Object, ObjectId, Stream};

use super::{
    DocumentProfiles, ImageEmbeddingOptions, ImageFit, QuarterTurn, decide_image_embed,
    prepare_pdf_image, with_source_image,
};

use super::layout::{ImageExportPreviewLayout, compute_image_export_layout};
use super::rotate::rotated_dimensions;
use super::xobject::{EmbeddedImageXObject, PreparedImage};

mod passthrough;
use passthrough::{try_prepare_original_page, try_prepare_positioned_original};

fn name(s: &[u8]) -> Object {
    Object::Name(s.to_vec())
}

fn int(n: i64) -> Object {
    Object::Integer(n)
}

fn build_image_content_stream(
    layout: ImageExportPreviewLayout,
    quarter_turns: QuarterTurn,
) -> String {
    let (a, b, c, d, e, f) = match quarter_turns {
        QuarterTurn::Identity => (
            layout.draw_width_pt,
            0.0,
            0.0,
            layout.draw_height_pt,
            layout.draw_x_pt,
            layout.draw_y_pt,
        ),
        QuarterTurn::Clockwise90 => (
            0.0,
            -layout.draw_height_pt,
            layout.draw_width_pt,
            0.0,
            layout.draw_x_pt,
            layout.draw_y_pt + layout.draw_height_pt,
        ),
        QuarterTurn::HalfTurn => (
            -layout.draw_width_pt,
            0.0,
            0.0,
            -layout.draw_height_pt,
            layout.draw_x_pt + layout.draw_width_pt,
            layout.draw_y_pt + layout.draw_height_pt,
        ),
        QuarterTurn::Clockwise270 => (
            0.0,
            layout.draw_height_pt,
            -layout.draw_width_pt,
            0.0,
            layout.draw_x_pt + layout.draw_width_pt,
            layout.draw_y_pt,
        ),
    };

    if layout.clip_to_page {
        format!(
            "q 0 0 {} {} re W n {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} cm /Im0 Do Q\n",
            layout.page_width_pt, layout.page_height_pt, a, b, c, d, e, f,
        )
    } else if layout.fill_background {
        format!(
            "1 g 0 0 {} {} re f q {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} cm /Im0 Do Q\n",
            layout.page_width_pt, layout.page_height_pt, a, b, c, d, e, f,
        )
    } else {
        format!(
            "q {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} cm /Im0 Do Q\n",
            a, b, c, d, e, f,
        )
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
            let (width, height) = rotated_dimensions(width, height, quarter_turns);
            let (width, height) = resize_to(width, height)?;
            Some(rotated_dimensions(width, height, quarter_turns))
        },
        |image, descriptor| {
            let (width, height) =
                rotated_dimensions(descriptor.width, descriptor.height, quarter_turns);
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
    let page_w = page.layout.page_width_pt as i64;
    let page_h = page.layout.page_height_pt as i64;
    let content = build_image_content_stream(page.layout, page.quarter_turns);

    let img_id = page.image.add_to(doc, profiles);

    let content_id = doc.add_object(Stream::new(Dictionary::new(), content.into_bytes()));

    let mut xobject = Dictionary::new();
    xobject.set("Im0", Object::Reference(img_id));
    let mut resources = Dictionary::new();
    resources.set("XObject", Object::Dictionary(xobject));

    let mut page_dict = Dictionary::new();
    page_dict.set("Type", name(b"Page"));
    page_dict.set(
        "MediaBox",
        Object::Array(vec![int(0), int(0), int(page_w), int(page_h)]),
    );
    page_dict.set("Resources", Object::Dictionary(resources));
    page_dict.set("Contents", Object::Reference(content_id));
    doc.add_object(Object::Dictionary(page_dict))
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

    if width == source_width_px && height == source_height_px {
        return None;
    }

    // Only downscale during export; upscaling is slow and reduces quality.
    if width > source_width_px || height > source_height_px {
        return None;
    }

    Some((width, height))
}
