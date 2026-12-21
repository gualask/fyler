use crate::shared::pdf::composition::PdfComposer;
use crate::shared::pdf::image_embedding::{
    ImageEmbeddingOptions, ImageFit, QuarterTurn, image_export_preview_layout, prepare_image_page,
};
use crate::shared::raster_compression::{
    ColorProfile, Raster, RasterColor, encode_jpeg_file, encode_png,
};

use anyhow::Context;
use image::{RgbImage, RgbaImage};
use lopdf::{Document as PdfDoc, Object};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_output_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "fyler-{}-{}.pdf",
        label,
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ))
}

fn save_doc_classic_for_test(doc: &mut PdfDoc, label: &str) -> anyhow::Result<PathBuf> {
    let output = temp_output_path(label);
    let mut file = File::create(&output).with_context(|| format!("create temp output {label}"))?;
    doc.compress();
    doc.save_to(&mut file)
        .with_context(|| format!("save temp output {label}"))?;
    drop(file);
    Ok(output)
}

fn remove_temp_output(path: &Path) {
    let _ = fs::remove_file(path);
}

fn page_image_filter(doc: &PdfDoc, page_index: usize) -> anyhow::Result<Option<Vec<u8>>> {
    match page_image_stream(doc, page_index)?.dict.get(b"Filter") {
        Ok(Object::Name(name)) => Ok(Some(name.clone())),
        Ok(Object::Array(filters)) => Ok(filters
            .first()
            .and_then(|value| value.as_name().ok())
            .map(|name| name.to_vec())),
        Err(_) => Ok(None),
        Ok(_) => Ok(None),
    }
}

fn page_image_stream(doc: &PdfDoc, page_index: usize) -> anyhow::Result<&lopdf::Stream> {
    let page_id = *doc
        .get_pages()
        .values()
        .nth(page_index)
        .context("missing page")?;
    let page = doc.get_dictionary(page_id)?;
    let resources = resolve_dict(doc, page.get(b"Resources")?)?;
    let xobject = resolve_dict(doc, resources.get(b"XObject")?)?;
    let image_id = xobject
        .get(b"Im0")?
        .as_reference()
        .context("missing Im0 reference")?;
    Ok(doc.get_object(image_id)?.as_stream()?)
}

fn page_image_stream_bytes(doc: &PdfDoc, page_index: usize) -> anyhow::Result<Vec<u8>> {
    Ok(page_image_stream(doc, page_index)?.content.clone())
}

fn resolve_dict<'a>(doc: &'a PdfDoc, object: &'a Object) -> anyhow::Result<&'a lopdf::Dictionary> {
    match object {
        Object::Dictionary(dict) => Ok(dict),
        Object::Reference(id) => Ok(doc.get_dictionary(*id)?),
        _ => anyhow::bail!("expected dictionary"),
    }
}

fn temp_image_path(label: &str, extension: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "fyler-image-{}-{}.{}",
        label,
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos(),
        extension
    ))
}

#[test]
fn original_jpeg_input_stays_dct_encoded() -> anyhow::Result<()> {
    let path = temp_image_path("original-jpeg", "jpg");
    RgbImage::from_pixel(1200, 800, image::Rgb([96, 132, 184])).save(&path)?;

    let mut composer = PdfComposer::new();
    composer.push_image_page(prepare_image_page(
        path.to_string_lossy().as_ref(),
        ImageFit::Fit,
        QuarterTurn::Identity,
        &ImageEmbeddingOptions::original(),
    )?);
    let doc = composer.finish()?;
    let filter = page_image_filter(&doc, 0)?;

    let _ = fs::remove_file(path);

    assert_eq!(filter.as_deref(), Some(b"DCTDecode".as_slice()));
    Ok(())
}

#[test]
fn original_jpeg_input_embeds_bytes_without_reencode() -> anyhow::Result<()> {
    let path = temp_image_path("original-jpeg-bytes", "jpg");
    RgbImage::from_pixel(1200, 800, image::Rgb([96, 132, 184])).save(&path)?;
    let original_bytes = fs::read(&path)?;

    let mut composer = PdfComposer::new();
    composer.push_image_page(prepare_image_page(
        path.to_string_lossy().as_ref(),
        ImageFit::Fit,
        QuarterTurn::Identity,
        &ImageEmbeddingOptions::original(),
    )?);
    let doc = composer.finish()?;
    let embedded_bytes = page_image_stream_bytes(&doc, 0)?;

    let _ = fs::remove_file(path);

    assert_eq!(embedded_bytes, original_bytes);
    Ok(())
}

#[test]
fn jpeg_content_under_a_png_name_embeds_bytes_without_reencode() -> anyhow::Result<()> {
    let path = temp_image_path("jpeg-named-png", "png");
    RgbImage::from_pixel(1200, 800, image::Rgb([96, 132, 184]))
        .save_with_format(&path, image::ImageFormat::Jpeg)?;
    let original_bytes = fs::read(&path)?;

    let mut composer = PdfComposer::new();
    composer.push_image_page(prepare_image_page(
        path.to_string_lossy().as_ref(),
        ImageFit::Fit,
        QuarterTurn::Identity,
        &ImageEmbeddingOptions::original(),
    )?);
    let doc = composer.finish()?;
    let embedded_bytes = page_image_stream_bytes(&doc, 0)?;

    let _ = fs::remove_file(path);

    assert_eq!(embedded_bytes, original_bytes);
    Ok(())
}

#[test]
fn rotated_jpeg_input_embeds_bytes_without_reencode() -> anyhow::Result<()> {
    let path = temp_image_path("rotated-jpeg-bytes", "jpg");
    RgbImage::from_pixel(1200, 800, image::Rgb([96, 132, 184])).save(&path)?;
    let original_bytes = fs::read(&path)?;

    let mut composer = PdfComposer::new();
    composer.push_image_page(prepare_image_page(
        path.to_string_lossy().as_ref(),
        ImageFit::Fit,
        QuarterTurn::Clockwise90,
        &ImageEmbeddingOptions::original(),
    )?);
    let doc = composer.finish()?;
    let embedded_bytes = page_image_stream_bytes(&doc, 0)?;

    let _ = fs::remove_file(path);

    assert_eq!(embedded_bytes, original_bytes);
    Ok(())
}

/// The image of a one-page document made from a PNG file that holds `image`.
fn png_page(
    label: &str,
    image: &image::DynamicImage,
    quarter_turns: QuarterTurn,
    optimize: &ImageEmbeddingOptions,
) -> anyhow::Result<(lopdf::Stream, Vec<u8>)> {
    let path = temp_image_path(label, "png");
    image.save(&path)?;
    let file = fs::read(&path)?;

    let mut composer = PdfComposer::new();
    composer.push_image_page(prepare_image_page(
        path.to_string_lossy().as_ref(),
        ImageFit::Contain,
        quarter_turns,
        optimize,
    )?);
    let doc = composer.finish()?;
    let _ = fs::remove_file(path);
    Ok((page_image_stream(&doc, 0)?.clone(), file))
}

fn gradient(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([x as u8, y as u8, (x + 2 * y) as u8])
    })
}

/// Lines of the same few letters, like a screenshot: PNG row filters make them larger.
fn text_screenshot(width: u32, height: u32) -> RgbImage {
    let letter_at = |column: u32, line: u32| (column * 7 + line * 13 + column * line) % 5;
    RgbImage::from_fn(width, height, |x, y| {
        let letter = letter_at(x / 8, y / 12);
        let ink = (0x9e37_79b9_u32.rotate_left(letter * 5) >> ((x % 8 + y % 12 * 8) % 32)) & 1;
        image::Rgb(if ink == 1 {
            [30, 90, 200]
        } else {
            [250, 250, 250]
        })
    })
}

#[test]
fn an_opaque_png_keeps_its_stored_rows_even_when_turned() -> anyhow::Result<()> {
    let pixels = gradient(300, 200);
    let gray = image::DynamicImage::from(pixels.clone()).into_luma8();

    for (image, color_space, samples) in [
        (
            pixels.clone().into(),
            b"DeviceRGB".as_slice(),
            pixels.into_raw(),
        ),
        (gray.clone().into(), b"DeviceGray", gray.into_raw()),
    ] {
        for turn in [QuarterTurn::Identity, QuarterTurn::Clockwise90] {
            let (stream, file) = png_page(
                "opaque-png",
                &image,
                turn,
                &ImageEmbeddingOptions::original(),
            )?;

            let length = stream.content.len();
            assert!(file.windows(length).any(|part| part == stream.content));
            assert_eq!(stream.dict.get(b"ColorSpace")?.as_name()?, color_space);
            assert_eq!(stream.dict.get(b"Width")?.as_i64()?, 300);
            assert_eq!(stream.get_plain_content()?, samples);
        }
    }
    Ok(())
}

#[test]
fn a_png_that_must_be_decoded_keeps_every_pixel_in_the_smaller_encoding() -> anyhow::Result<()> {
    for (label, pixels, filtered) in [
        ("gradient", gradient(400, 240), true),
        ("text", text_screenshot(400, 240), false),
    ] {
        let with_alpha = image::DynamicImage::from(pixels.clone()).into_rgba8();

        let (stream, _) = png_page(
            label,
            &with_alpha.into(),
            QuarterTurn::Identity,
            &ImageEmbeddingOptions::original(),
        )?;

        assert_eq!(stream.dict.get(b"Filter")?.as_name()?, b"FlateDecode");
        assert_eq!(stream.dict.has(b"DecodeParms"), filtered, "{label}");
        assert_eq!(stream.get_plain_content()?, pixels.into_raw(), "{label}");
    }
    Ok(())
}

#[test]
fn an_opaque_png_above_the_target_dpi_is_scaled_without_loss_of_class() -> anyhow::Result<()> {
    let (stream, _) = png_page(
        "large-png",
        &gradient(3000, 1000).into(),
        QuarterTurn::Identity,
        &ImageEmbeddingOptions {
            preset: crate::shared::raster_compression::CompressionPreset::Light,
            jpeg_quality: None,
            target_dpi: Some(220),
        },
    )?;

    // The page is 595 points wide.
    assert_eq!(stream.dict.get(b"Width")?.as_i64()?, 1818);
    assert_eq!(stream.dict.get(b"Filter")?.as_name()?, b"FlateDecode");
    Ok(())
}

#[test]
fn balanced_png_input_uses_jpeg_encoding() -> anyhow::Result<()> {
    let path = temp_image_path("balanced-png", "png");
    RgbImage::from_pixel(1200, 800, image::Rgb([24, 48, 72])).save(&path)?;

    let mut composer = PdfComposer::new();
    composer.push_image_page(prepare_image_page(
        path.to_string_lossy().as_ref(),
        ImageFit::Fit,
        QuarterTurn::Identity,
        &ImageEmbeddingOptions {
            preset: crate::shared::raster_compression::CompressionPreset::Balanced,
            jpeg_quality: None,
            target_dpi: Some(170),
        },
    )?);
    let doc = composer.finish()?;
    let filter = page_image_filter(&doc, 0)?;

    let _ = fs::remove_file(path);

    assert_eq!(filter.as_deref(), Some(b"DCTDecode".as_slice()));
    Ok(())
}

#[test]
fn balanced_alpha_png_flattens_to_renderable_jpeg_page() -> anyhow::Result<()> {
    let path = temp_image_path("balanced-alpha-png", "png");
    RgbaImage::from_pixel(640, 360, image::Rgba([0, 64, 255, 128])).save(&path)?;

    let mut composer = PdfComposer::new();
    composer.push_image_page(prepare_image_page(
        path.to_string_lossy().as_ref(),
        ImageFit::Contain,
        QuarterTurn::Identity,
        &ImageEmbeddingOptions {
            preset: crate::shared::raster_compression::CompressionPreset::Balanced,
            jpeg_quality: None,
            target_dpi: Some(170),
        },
    )?);
    let mut doc = composer.finish()?;
    let filter = page_image_filter(&doc, 0)?;
    let output = save_doc_classic_for_test(&mut doc, "balanced-alpha-png")
        .unwrap_or_else(|error| panic!("balanced alpha png failed to save: {error:#}"));
    let reloaded = PdfDoc::load(&output)?;

    remove_temp_output(&output);
    let _ = fs::remove_file(path);

    assert_eq!(filter.as_deref(), Some(b"DCTDecode".as_slice()));
    assert_eq!(reloaded.get_pages().len(), 1);
    Ok(())
}

/// The corners show whether a picture that is reduced and turned is turned the right way.
#[test]
fn a_jpeg_reduced_for_the_page_is_turned_clockwise() -> anyhow::Result<()> {
    const CORNERS: [[u8; 3]; 4] = [[220, 40, 40], [40, 200, 60], [40, 60, 220], [230, 220, 60]];
    let path = temp_image_path("turned-jpeg", "jpg");
    RgbImage::from_fn(4000, 2000, |x, y| {
        image::Rgb(CORNERS[(x / 2000 + y / 1000 * 2) as usize])
    })
    .save(&path)?;

    let page = prepare_image_page(
        path.to_string_lossy().as_ref(),
        ImageFit::Contain,
        QuarterTurn::Clockwise90,
        &ImageEmbeddingOptions {
            preset: crate::shared::raster_compression::CompressionPreset::Compact,
            jpeg_quality: None,
            target_dpi: Some(120),
        },
    );
    let _ = fs::remove_file(path);
    let mut composer = PdfComposer::new();
    composer.push_image_page(page?);
    let embedded = image::load_from_memory(&page_image_stream_bytes(&composer.finish()?, 0)?)?;

    // The A4 page is 842 points high and the turned picture is twice as high as it is wide.
    let picture = embedded.into_rgb8();
    let (width, height) = picture.dimensions();
    assert_eq!((width, height), (702, 1403));
    let [top_left, top_right, bottom_left, bottom_right] = CORNERS;
    for (x, y, expected) in [
        (width / 4, height / 4, bottom_left),
        (width * 3 / 4, height / 4, top_left),
        (width / 4, height * 3 / 4, bottom_right),
        (width * 3 / 4, height * 3 / 4, top_right),
    ] {
        let shown = picture.get_pixel(x, y).0;
        assert!(
            (0..3).all(|channel| shown[channel].abs_diff(expected[channel]) <= 6),
            "{shown:?} instead of {expected:?} at {x},{y}"
        );
    }
    Ok(())
}

#[test]
fn rotated_image_preview_layout_matches_swapped_dimensions() -> anyhow::Result<()> {
    let path = std::env::temp_dir().join("fyler-rotated-preview-layout.png");
    RgbImage::new(800, 400).save(&path)?;

    let layout = image_export_preview_layout(
        path.to_string_lossy().as_ref(),
        ImageFit::Fit,
        QuarterTurn::Clockwise90,
    )?;

    assert_eq!(layout.page_width_pt, 300.0);
    assert_eq!(layout.page_height_pt, 600.0);
    let _ = fs::remove_file(path);
    Ok(())
}

#[test]
fn pages_describe_their_images_with_the_profile_of_the_source() -> anyhow::Result<()> {
    let profile = ColorProfile::display_p3();
    let raster = Raster::new(300, 200, RasterColor::Rgb, gradient(300, 200).into_raw());
    let folder = tempfile::tempdir()?;
    let photo = folder.path().join("photo.jpg");
    let picture = folder.path().join("picture.png");
    fs::write(
        &photo,
        encode_jpeg_file(raster.data(), 300, 200, 95, Some(&profile))?,
    )?;
    fs::write(&picture, encode_png(&raster, Some(&profile))?)?;

    let mut composer = PdfComposer::new();
    let balanced = ImageEmbeddingOptions {
        preset: crate::shared::raster_compression::CompressionPreset::Balanced,
        jpeg_quality: Some(80),
        target_dpi: Some(170),
    };
    // Their data as it is, then decoded and encoded again.
    for options in [ImageEmbeddingOptions::original(), balanced] {
        for path in [&photo, &picture] {
            composer.push_image_page(prepare_image_page(
                path.to_string_lossy().as_ref(),
                ImageFit::Contain,
                QuarterTurn::Identity,
                &options,
            )?);
        }
    }
    let doc = composer.finish()?;

    let color_space = page_image_stream(&doc, 0)?.dict.get(b"ColorSpace")?;
    let [Object::Name(kind), Object::Reference(id)] = color_space.as_array()?.as_slice() else {
        anyhow::bail!("expected a color space with a profile");
    };
    assert_eq!(kind, b"ICCBased");
    let embedded = doc.get_object(*id)?.as_stream()?;
    assert_eq!(embedded.content, profile.icc());
    assert_eq!(embedded.dict.get(b"N")?.as_i64()?, 3);
    for page in 1..4 {
        assert_eq!(
            page_image_stream(&doc, page)?.dict.get(b"ColorSpace")?,
            color_space,
            "every image shares the one profile of the document"
        );
    }
    Ok(())
}
