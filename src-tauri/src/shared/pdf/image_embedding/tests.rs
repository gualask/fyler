use crate::shared::pdf::composition::PdfComposer;
use crate::shared::pdf::image_embedding::{
    ImageEmbeddingOptions, ImageFit, QuarterTurn, image_export_preview_layout, prepare_image_page,
};
use crate::shared::raster_compression::{
    ColorProfile, Raster, RasterColor, encode_jpeg_file, encode_png,
};

use anyhow::Context;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ImageEncoder, RgbImage, RgbaImage};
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
    let file = png_file(image, CompressionType::Fast)?;
    Ok((png_file_page(label, &file, quarter_turns, optimize)?, file))
}

fn png_file(image: &image::DynamicImage, compression: CompressionType) -> anyhow::Result<Vec<u8>> {
    let mut file = Vec::new();
    image.write_with_encoder(PngEncoder::new_with_quality(
        &mut file,
        compression,
        FilterType::Adaptive,
    ))?;
    Ok(file)
}

/// The image of a one-page document made from the bytes of a PNG file.
fn png_file_page(
    label: &str,
    file: &[u8],
    quarter_turns: QuarterTurn,
    optimize: &ImageEmbeddingOptions,
) -> anyhow::Result<lopdf::Stream> {
    let path = temp_image_path(label, "png");
    fs::write(&path, file)?;
    let page = prepare_image_page(
        path.to_string_lossy().as_ref(),
        ImageFit::Contain,
        quarter_turns,
        optimize,
    );
    let _ = fs::remove_file(path);

    let mut composer = PdfComposer::new();
    composer.push_image_page(page?);
    Ok(page_image_stream(&composer.finish()?, 0)?.clone())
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
fn an_opaque_png_its_file_hardly_compresses_is_packed_again() -> anyhow::Result<()> {
    let rgb = image::DynamicImage::from(gradient(300, 200));
    let gray = image::DynamicImage::from(rgb.to_luma8());

    for (image, color_space) in [(rgb, b"DeviceRGB".as_slice()), (gray, b"DeviceGray")] {
        for (turn, upright, width) in [
            (QuarterTurn::Identity, image.clone(), 300),
            (QuarterTurn::Clockwise90, image.rotate90(), 200),
        ] {
            let samples = upright.into_bytes();
            let file = png_file(&image, CompressionType::Uncompressed)?;
            assert!(file.len() > samples.len());

            let stream =
                png_file_page("loose-png", &file, turn, &ImageEmbeddingOptions::original())?;

            assert!(stream.content.len() < samples.len() / 2);
            assert_eq!(stream.dict.get(b"ColorSpace")?.as_name()?, color_space);
            assert_eq!(stream.dict.get(b"Width")?.as_i64()?, width);
            assert_eq!(stream.get_plain_content()?, samples);
        }
    }
    Ok(())
}

#[test]
fn a_gray_image_stays_gray_however_it_is_encoded() -> anyhow::Result<()> {
    use crate::shared::raster_compression::CompressionPreset;

    let gray = image::DynamicImage::from(gradient(600, 200)).into_luma8();
    let faded = image::GrayAlphaImage::from_fn(600, 200, |x, y| {
        image::LumaA([gray.get_pixel(x, y).0[0], x as u8])
    });
    let folder = tempfile::tempdir()?;
    // The page is 595 points wide: every image is reduced.
    let options = |preset| ImageEmbeddingOptions {
        preset,
        jpeg_quality: None,
        target_dpi: Some(40),
    };
    for (name, image) in [
        ("gray.png", image::DynamicImage::from(gray.clone())),
        ("faded.png", faded.into()),
        ("gray.jpg", gray.into()),
    ] {
        let path = folder.path().join(name);
        image.save(&path)?;
        for options in [
            options(CompressionPreset::Light),
            options(CompressionPreset::Balanced),
        ] {
            let mut composer = PdfComposer::new();
            composer.push_image_page(prepare_image_page(
                path.to_string_lossy().as_ref(),
                ImageFit::Contain,
                QuarterTurn::Identity,
                &options,
            )?);
            let doc = composer.finish()?;
            let stream = page_image_stream(&doc, 0)?;

            let label = format!("{name} {:?}", options.preset);
            let color_space = stream.dict.get(b"ColorSpace")?.as_name()?;
            assert_eq!(color_space, b"DeviceGray", "{label}");
            assert!(stream.dict.get(b"Width")?.as_i64()? < 600, "{label}");
            if stream.dict.get(b"Filter")?.as_name()? == b"DCTDecode" {
                let jpeg = image::load_from_memory(&stream.content)?;
                assert_eq!(jpeg.color(), image::ColorType::L8, "{label}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_gray_png_keeps_its_rows_and_the_profile_that_describes_them() -> anyhow::Result<()> {
    let gray = image::DynamicImage::from(gradient(300, 200)).into_luma8();
    let profile = ColorProfile::dark_gray();
    let mut file = Vec::new();
    let mut encoder = PngEncoder::new(&mut file);
    encoder.set_icc_profile(profile.icc().to_vec())?;
    gray.write_with_encoder(encoder)?;

    let stream = png_file_page(
        "gray-profile",
        &file,
        QuarterTurn::Identity,
        &ImageEmbeddingOptions::original(),
    )?;

    assert_eq!(stream.get_plain_content()?, gray.into_raw());
    let color_space = stream.dict.get(b"ColorSpace")?.as_array()?;
    assert_eq!(color_space[0].as_name()?, b"ICCBased");
    Ok(())
}

#[test]
fn a_png_damaged_after_its_import_fails_instead_of_entering_the_document() -> anyhow::Result<()> {
    for compression in [CompressionType::Fast, CompressionType::Uncompressed] {
        let mut file = png_file(&gradient(300, 200).into(), compression)?;
        let middle = file.len() / 2;
        file[middle] ^= 0x5a;

        let page = png_file_page(
            "damaged-png",
            &file,
            QuarterTurn::Identity,
            &ImageEmbeddingOptions::original(),
        );

        assert!(page.is_err(), "{compression:?}");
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
    fs::write(&photo, encode_jpeg_file(&raster, 95, Some(&profile))?)?;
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

/// A photo a little over the resolution asked for stays as it is, and one clearly over it comes
/// down to it, whether it is a file or already inside a PDF.
#[test]
fn an_image_file_and_an_image_inside_a_pdf_are_reduced_alike() -> anyhow::Result<()> {
    use crate::shared::pdf::optimization::{OptimizationOptions, optimize_standalone_images};
    use crate::shared::raster_compression::{CompressionPreset, resolve_page_profile};

    let folder = tempfile::tempdir()?;
    let page = |path: &Path, options: &ImageEmbeddingOptions| -> anyhow::Result<PdfDoc> {
        let mut composer = PdfComposer::new();
        composer.push_image_page(prepare_image_page(
            path.to_string_lossy().as_ref(),
            ImageFit::Contain,
            QuarterTurn::Identity,
            options,
        )?);
        composer.finish()
    };
    let width = |doc: &PdfDoc| -> anyhow::Result<i64> {
        Ok(page_image_stream(doc, 0)?.dict.get(b"Width")?.as_i64()?)
    };

    // The page is 595 points wide: 194 and 197 DPI around the 195 that Balanced tolerates, then 144
    // and 147 around the 145 of Compact.
    for (preset, side, expected) in [
        (CompressionPreset::Balanced, 1603, 1603),
        (CompressionPreset::Balanced, 1628, 1405),
        (CompressionPreset::Compact, 1190, 1190),
        (CompressionPreset::Compact, 1215, 992),
    ] {
        let path = folder.path().join(format!("{side}.jpg"));
        let photo = Raster::new(
            side,
            side,
            RasterColor::Rgb,
            gradient(side, side).into_raw(),
        );
        fs::write(&path, encode_jpeg_file(&photo, 100, None)?)?;
        let profile = resolve_page_profile(preset, None);

        let from_file = page(&path, &profile.into())?;
        let mut from_pdf = page(&path, &ImageEmbeddingOptions::original())?;
        optimize_standalone_images(&mut from_pdf, &OptimizationOptions::from(profile))?;

        assert_eq!(width(&from_file)?, expected, "{preset:?} {side} as a file");
        assert_eq!(width(&from_pdf)?, expected, "{preset:?} {side} in a PDF");
        if i64::from(side) == expected {
            assert_eq!(page_image_stream_bytes(&from_file, 0)?, fs::read(&path)?);
        }
    }
    Ok(())
}
