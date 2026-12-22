use super::generic::load_generic_source_image;
use super::{
    SourceImageFormat, enter_image_decode, image_decode_limits, is_multi_page_tiff, source_format,
    source_image_dimensions, source_image_format, with_source_image,
};
use crate::shared::raster_compression::{
    ColorProfile, JpegColor, encode_jpeg, generate_image_preview, test_images,
};
use anyhow::Context;
use image::{
    DynamicImage, GenericImageView, GrayImage, ImageEncoder, ImageFormat, ImageReader, RgbImage,
    codecs::png::PngEncoder,
};
use std::io::Cursor;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn detects_jpeg_format() {
    assert_eq!(
        source_format(Some(ImageFormat::Jpeg)),
        SourceImageFormat::Jpeg
    );
}

#[test]
fn detects_png_format() {
    assert_eq!(
        source_format(Some(ImageFormat::Png)),
        SourceImageFormat::Png
    );
}

#[test]
fn detects_webp_format() {
    assert_eq!(
        source_format(Some(ImageFormat::WebP)),
        SourceImageFormat::WebP
    );
}

fn jpeg_with_orientation(width: u32, height: u32, orientation: u16) -> anyhow::Result<Vec<u8>> {
    let mut jpeg = crate::shared::raster_compression::encode_jpeg(
        &vec![96; (width * height * 3) as usize],
        width,
        height,
        crate::shared::raster_compression::JpegColor::Rgb,
        92,
    )?;
    let mut exif = vec![
        b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0,
    ];
    exif.extend_from_slice(&orientation.to_le_bytes());
    exif.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    let mut app1 = b"Exif\0\0".to_vec();
    app1.extend_from_slice(&exif);
    let segment_len = u16::try_from(app1.len() + 2)?;
    let mut oriented = vec![0xff, 0xd8, 0xff, 0xe1];
    oriented.extend_from_slice(&segment_len.to_be_bytes());
    oriented.extend_from_slice(&app1);
    oriented.extend_from_slice(&jpeg.split_off(2));
    Ok(oriented)
}

#[test]
fn source_dimensions_and_decode_apply_exif_orientation() -> anyhow::Result<()> {
    let path = std::env::temp_dir().join(format!(
        "fyler-oriented-source-{}.jpg",
        uuid::Uuid::new_v4()
    ));
    std::fs::write(&path, jpeg_with_orientation(4, 2, 6)?)?;

    assert_eq!(
        source_image_dimensions(path.to_string_lossy().as_ref())?,
        (2, 4)
    );
    with_source_image(
        path.to_string_lossy().as_ref(),
        |_, _| None,
        |image, descriptor| {
            assert_eq!(image.dimensions(), (2, 4));
            assert_eq!((descriptor.width, descriptor.height), (2, 4));
            Ok(())
        },
    )?;

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn a_jpeg_to_reduce_is_loaded_smaller_and_still_tells_its_size() -> anyhow::Result<()> {
    const TURNED_CLOCKWISE: u16 = 6;
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("photo.jpg");
    std::fs::write(&path, jpeg_with_orientation(640, 320, TURNED_CLOCKWISE)?)?;

    with_source_image(
        path.to_string_lossy().as_ref(),
        |width, height| {
            assert_eq!((width, height), (320, 640));
            Some((70, 140))
        },
        |image, descriptor| {
            assert_eq!(image.dimensions(), (80, 160));
            assert_eq!((descriptor.width, descriptor.height), (320, 640));
            Ok(())
        },
    )
}

#[test]
fn a_source_reports_the_format_of_its_content_whatever_its_name() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let picture = RgbImage::from_pixel(4, 2, image::Rgb([50, 100, 150]));
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, ImageFormat::Png)?;
    let mut jpeg = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut jpeg, ImageFormat::Jpeg)?;
    let webp = webpx::EncoderConfig::new()
        .quality(92.0)
        .encode_rgb(picture.as_raw(), 4, 2, webpx::Unstoppable)
        .map_err(|error| anyhow::anyhow!("{error}"))?;

    for (name, bytes, format) in [
        ("webp-content.jpg", webp, SourceImageFormat::WebP),
        ("png-content.webp", png.into_inner(), SourceImageFormat::Png),
        (
            "jpeg-content.png",
            jpeg.into_inner(),
            SourceImageFormat::Jpeg,
        ),
    ] {
        let path = directory.path().join(name);
        std::fs::write(&path, bytes)?;
        let path = path.to_string_lossy();

        assert_eq!(source_image_format(&path)?, format, "{name}");
        assert_eq!(source_image_dimensions(&path)?, (4, 2), "{name}");
        with_source_image(
            &path,
            |_, _| None,
            |image, descriptor| {
                assert_eq!(image.dimensions(), (4, 2), "{name}");
                assert_eq!(descriptor.format, format, "{name}");
                Ok(())
            },
        )?;
    }
    Ok(())
}

#[test]
fn small_source_images_are_worked_on_at_the_same_time() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("small.png");
    RgbImage::new(2, 2).save(&path)?;
    let path = path.to_string_lossy();

    let (sender, receiver) = mpsc::channel();
    with_source_image(
        &path,
        |_, _| None,
        |_, _| {
            std::thread::scope(|scope| {
                scope.spawn(|| sender.send(with_source_image(&path, |_, _| None, |_, _| Ok(()))));
                receiver.recv_timeout(Duration::from_secs(10))
            })
            .context("the second image waited for the first")?
        },
    )
}

/// Adds a profile to a JPEG, in the one segment a small profile takes.
fn with_profile(mut jpeg: Vec<u8>, profile: &ColorProfile) -> anyhow::Result<Vec<u8>> {
    let mut segment = vec![0xff, 0xe2];
    segment.extend_from_slice(&u16::try_from(profile.icc().len() + 16)?.to_be_bytes());
    segment.extend_from_slice(b"ICC_PROFILE\0\x01\x01");
    segment.extend_from_slice(profile.icc());
    jpeg.splice(2..2, segment);
    Ok(jpeg)
}

#[test]
fn a_decoded_source_keeps_the_look_its_profile_describes() -> anyhow::Result<()> {
    const SIZE: (u32, u32) = (32, 16);
    let jpeg = |pixel: &[u8], color| {
        encode_jpeg(
            &pixel.repeat((SIZE.0 * SIZE.1) as usize),
            SIZE.0,
            SIZE.1,
            color,
            95,
        )
    };
    let png = |image: DynamicImage, profile: &ColorProfile| -> anyhow::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = PngEncoder::new(&mut bytes);
        encoder.set_icc_profile(profile.icc().to_vec())?;
        image.write_with_encoder(encoder)?;
        Ok(bytes)
    };
    let p3 = ColorProfile::display_p3();
    let gray = ColorProfile::dark_gray();
    let ink = ColorProfile::black_ink_only();
    let red = [200, 60, 30];
    let red_webp = webpx::EncoderConfig::new()
        .quality(95.0)
        .icc_profile(p3.icc())
        .encode_rgb(&red.repeat(32 * 16), 32, 16, webpx::Unstoppable)
        .map_err(|error| anyhow::anyhow!("{error}"))?;

    // Red keeps its samples along with their profile. The others end up in sRGB, where the middle
    // of the dark gray is darker and the inks that print nothing leave the paper white. The file
    // describes its samples all the same.
    let dark = 100;
    let cases = [
        (
            "RGB JPEG",
            with_profile(jpeg(&red, JpegColor::Rgb)?, &p3)?,
            red,
            Some(&p3),
            Some(&p3),
        ),
        (
            "RGB PNG",
            png(RgbImage::from_pixel(32, 16, image::Rgb(red)).into(), &p3)?,
            red,
            Some(&p3),
            Some(&p3),
        ),
        ("WebP", red_webp, red, Some(&p3), Some(&p3)),
        (
            "gray JPEG",
            with_profile(jpeg(&[128], JpegColor::Luma)?, &gray)?,
            [dark; 3],
            None,
            Some(&gray),
        ),
        (
            "gray PNG",
            png(
                GrayImage::from_pixel(32, 16, image::Luma([128])).into(),
                &gray,
            )?,
            [dark; 3],
            None,
            Some(&gray),
        ),
        (
            "CMYK JPEG, colored inks",
            with_profile(jpeg(&[200, 40, 90, 0], JpegColor::Cmyk)?, &ink)?,
            [255; 3],
            None,
            Some(&ink),
        ),
        (
            "CMYK JPEG, black ink",
            with_profile(jpeg(&[0, 0, 0, 255], JpegColor::Cmyk)?, &ink)?,
            [0; 3],
            None,
            Some(&ink),
        ),
        (
            "RGB JPEG with the profile of a gray",
            with_profile(jpeg(&red, JpegColor::Rgb)?, &gray)?,
            red,
            None,
            None,
        ),
    ];
    let folder = tempfile::tempdir()?;
    for (name, bytes, expected, profile, stored) in cases {
        let path = folder.path().join(name);
        std::fs::write(&path, bytes)?;
        with_source_image(
            path.to_string_lossy().as_ref(),
            |_, _| None,
            |image, descriptor| {
                assert_eq!(descriptor.color_profile.as_ref(), profile, "{name}");
                assert_eq!(descriptor.stored_profile.as_ref(), stored, "{name}");
                assert_eq!(
                    !image.color().has_color(),
                    name.starts_with("gray"),
                    "{name}"
                );
                let pixel = image.into_rgb8().get_pixel(8, 8).0;
                assert!(
                    (0..3).all(|channel| pixel[channel].abs_diff(expected[channel]) <= 6),
                    "{name}: {pixel:?} instead of {expected:?}"
                );
                Ok(())
            },
        )?;
    }
    Ok(())
}

/// A PNG compresses its profile: a small file can hold one that fills the memory.
#[test]
fn a_png_profile_that_inflates_over_the_limit_is_left_out() -> anyhow::Result<()> {
    let mut icc = ColorProfile::display_p3().icc().to_vec();
    icc.resize(1024 * 1024, 0);
    let mut png = Vec::new();
    let mut encoder = PngEncoder::new(&mut png);
    encoder.set_icc_profile(icc.clone())?;
    RgbImage::new(2, 2).write_with_encoder(encoder)?;
    let mut tight = image::Limits::default();
    tight.max_alloc = Some(64 * 1024);
    assert!(png.len() < 64 * 1024);

    for (limits, expected) in [(image_decode_limits(), Some(icc.as_slice())), (tight, None)] {
        let mut reader = ImageReader::with_format(Cursor::new(&png), ImageFormat::Png);
        reader.limits(limits);
        let (_, descriptor, _permit) = load_generic_source_image(reader, enter_image_decode())?;

        let stored = descriptor.stored_profile.as_ref();
        assert_eq!(stored.map(ColorProfile::icc), expected);
    }
    Ok(())
}

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

#[test]
fn an_animated_image_gives_its_first_picture_in_every_format() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    for (name, bytes) in [
        ("animated.gif", test_images::animated_gif(&[RED, BLUE])?),
        ("animated.png", test_images::animated_png(&[RED, BLUE])?),
        ("animated.webp", test_images::animated_webp(&[RED, BLUE])?),
    ] {
        let path = directory.path().join(name);
        std::fs::write(&path, bytes)?;
        let path = path.to_string_lossy();

        with_source_image(
            &path,
            |_, _| None,
            |image, descriptor| {
                assert_eq!((descriptor.width, descriptor.height), (8, 8), "{name}");
                let picture = image.to_rgb8();
                assert_eq!(picture.dimensions(), (8, 8), "{name}");
                assert!(picture.pixels().all(|pixel| pixel.0 == RED), "{name}");
                Ok(())
            },
        )?;
        let preview = generate_image_preview(&path, 4)?;
        let preview = image::load_from_memory(&preview)?.to_rgb8();
        assert_eq!(preview.dimensions(), (4, 4), "{name}");
        let [red, _, blue] = preview.get_pixel(1, 1).0;
        assert!(red > 200 && blue < 50, "{name}");
    }
    Ok(())
}

#[test]
fn only_a_tiff_with_other_pages_is_a_document_of_several_pages() -> anyhow::Result<()> {
    const THUMBNAIL: Option<u32> = Some(0b001);
    const PAGE: Option<u32> = Some(0b010);
    const MASK: Option<u32> = Some(0b100);
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("scan.tif");
    let path = path.to_string_lossy();

    for (images, expected) in [
        (vec![(RED, None)], false),
        (vec![(RED, PAGE)], false),
        (vec![(RED, None), (BLUE, THUMBNAIL)], false),
        (vec![(RED, None), (BLUE, MASK)], false),
        (vec![(RED, None), (BLUE, None)], true),
        (vec![(RED, PAGE), (BLUE, PAGE)], true),
        (vec![(RED, None), (BLUE, THUMBNAIL), (BLUE, PAGE)], true),
    ] {
        std::fs::write(&*path, test_images::tiff_of(&images)?)?;
        assert_eq!(is_multi_page_tiff(&path)?, expected, "{images:?}");
    }

    std::fs::write(&*path, test_images::animated_gif(&[RED, BLUE])?)?;
    assert!(!is_multi_page_tiff(&path)?);
    Ok(())
}
