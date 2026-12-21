use anyhow::{Context, Result};
use image::RgbImage;

use super::source::{
    SourceImageFormat, enter_image_decode, load_reduced_webp, load_source_image,
    source_image_format,
};
use super::{ColorProfile, Raster, encode_jpeg_file, flatten_to_white_rgb};

const IMAGE_PREVIEW_JPEG_QUALITY: u8 = 86;

fn preview_dimensions(width: u32, height: u32, max_long_side: u32) -> Option<(u32, u32)> {
    let long_side = width.max(height);
    if long_side <= max_long_side {
        return None;
    }

    let next_width =
        ((u64::from(width) * u64::from(max_long_side)) / u64::from(long_side)).max(1) as u32;
    let next_height =
        ((u64::from(height) * u64::from(max_long_side)) / u64::from(long_side)).max(1) as u32;
    Some((next_width, next_height))
}

fn target_dimensions(width: u32, height: u32, max_long_side: u32) -> (u32, u32) {
    preview_dimensions(width, height, max_long_side).unwrap_or((width, height))
}

fn resize_rgb(image: RgbImage, dimensions: (u32, u32)) -> Result<RgbImage> {
    if image.dimensions() == dimensions {
        return Ok(image);
    }
    let raster = Raster::from_rgb_image(image).resize(Some(dimensions))?;
    RgbImage::from_raw(raster.width(), raster.height(), raster.into_data())
        .context("create resized image preview")
}

/// Decodes a source to the pixels of its preview, with the profile that describes them.
fn decode_preview(path: &str, max_long_side: u32) -> Result<(RgbImage, Option<ColorProfile>)> {
    let target = |width, height| target_dimensions(width, height, max_long_side);
    let entry = enter_image_decode();
    let (image, descriptor, _permit) = match source_image_format(path)? {
        SourceImageFormat::WebP => load_reduced_webp(path, entry, target)?,
        _ => load_source_image(path, entry, |width, height| Some(target(width, height)))?,
    };
    let preview = resize_rgb(
        flatten_to_white_rgb(image),
        target(descriptor.width, descriptor.height),
    )?;
    Ok((preview, descriptor.color_profile))
}

/// Generates a bounded JPEG display preview using the most efficient decoder for the source.
///
/// The decoder follows the source's content, not its name. Whichever decoder runs, the preview
/// shows the picture as the source's metadata orients it.
pub(crate) fn generate_image_preview(path: &str, max_long_side: u32) -> Result<Vec<u8>> {
    anyhow::ensure!(
        max_long_side > 0,
        "image preview dimensions must be positive"
    );
    let (rgb, profile) = decode_preview(path, max_long_side)?;
    encode_jpeg_file(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        IMAGE_PREVIEW_JPEG_QUALITY,
        profile.as_ref(),
    )
    .context("encode image preview")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use image::{GenericImageView, RgbImage};

    use super::generate_image_preview;
    use crate::shared::raster_compression::{
        ColorProfile, JpegColor, JpegSource, Raster, RasterColor, encode_jpeg, encode_jpeg_file,
        encode_webp, source_image_dimensions, with_source_image,
    };

    const QUADRANT_COLORS: [[u8; 3]; 4] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]];

    /// A 64x32 picture of four flat quadrants, so each EXIF transform gives a different picture.
    fn quadrant_pixels() -> Vec<u8> {
        let mut pixels = Vec::with_capacity(64 * 32 * 3);
        for y in 0..32 {
            for x in 0..64 {
                let quadrant = usize::from(x >= 32) + 2 * usize::from(y >= 16);
                pixels.extend_from_slice(&QUADRANT_COLORS[quadrant]);
            }
        }
        pixels
    }

    fn orientation_exif(orientation: u16) -> Vec<u8> {
        let mut exif = vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0,
        ];
        exif.extend_from_slice(&orientation.to_le_bytes());
        exif.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        exif
    }

    fn jpeg_with_orientation(orientation: u16) -> anyhow::Result<Vec<u8>> {
        let mut jpeg = encode_jpeg(&quadrant_pixels(), 64, 32, JpegColor::Rgb, 95)?;
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&orientation_exif(orientation));
        let mut segment = vec![0xff, 0xe1];
        segment.extend_from_slice(&u16::try_from(app1.len() + 2)?.to_be_bytes());
        segment.extend_from_slice(&app1);
        jpeg.splice(2..2, segment);
        Ok(jpeg)
    }

    fn webp_with_orientation(orientation: u16) -> anyhow::Result<Vec<u8>> {
        let webp = webpx::EncoderConfig::new()
            .quality(95.0)
            .encode_rgb(&quadrant_pixels(), 64, 32, webpx::Unstoppable)
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        webpx::embed_exif(&webp, &orientation_exif(orientation))
            .map_err(|error| anyhow::anyhow!("{error}"))
    }

    fn png_quadrants() -> anyhow::Result<Vec<u8>> {
        let picture = RgbImage::from_raw(64, 32, quadrant_pixels())
            .ok_or_else(|| anyhow::anyhow!("quadrant picture has the wrong size"))?;
        let mut png = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut png, image::ImageFormat::Png)?;
        Ok(png.into_inner())
    }

    fn quadrant_centers(image: &RgbImage) -> [[u8; 3]; 4] {
        let (width, height) = image.dimensions();
        [(1, 1), (3, 1), (1, 3), (3, 3)]
            .map(|(x, y)| image.get_pixel(x * width / 4, y * height / 4).0)
    }

    fn assert_preview_shows_the_exported_picture(path: &std::path::Path) -> anyhow::Result<()> {
        let path = path.to_string_lossy();
        let exported = with_source_image(&path, |_, _| None, |image, _| Ok(image.into_rgb8()))?;
        let preview = image::load_from_memory(&generate_image_preview(&path, 32)?)?.into_rgb8();

        assert_eq!(
            (preview.width() * 2, preview.height() * 2),
            source_image_dimensions(&path)?,
            "{path}: the preview keeps the proportions reported for the source"
        );
        let shown = quadrant_centers(&preview);
        for (shown, exported) in shown.iter().zip(quadrant_centers(&exported)) {
            let distance = (0..3).map(|channel| shown[channel].abs_diff(exported[channel]));
            assert!(
                distance.max() <= Some(48),
                "{path}: the preview shows {shown:?} where the export has {exported:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn preview_shows_the_exported_picture_for_every_exif_orientation() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        for orientation in 1..=8 {
            let jpeg = directory.path().join(format!("photo-{orientation}.jpg"));
            fs::write(&jpeg, jpeg_with_orientation(orientation)?)?;
            assert_preview_shows_the_exported_picture(&jpeg)?;

            let webp = directory.path().join(format!("photo-{orientation}.webp"));
            fs::write(&webp, webp_with_orientation(orientation)?)?;
            assert_preview_shows_the_exported_picture(&webp)?;
        }
        Ok(())
    }

    #[test]
    fn preview_follows_the_content_when_the_name_says_another_format() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let sources = [
            ("webp-content.jpg", webp_with_orientation(1)?),
            ("png-content.webp", png_quadrants()?),
            ("jpeg-content.webp", jpeg_with_orientation(1)?),
        ];
        for (name, bytes) in sources {
            let path = directory.path().join(name);
            fs::write(&path, bytes)?;
            assert_preview_shows_the_exported_picture(&path)?;
        }
        Ok(())
    }

    #[test]
    fn jpeg_preview_keeps_the_exact_requested_dimensions() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("wide.jpg");
        let encoded = encode_jpeg(&vec![128; 3200 * 800 * 3], 3200, 800, JpegColor::Rgb, 90)?;
        fs::write(&path, encoded)?;

        let preview = generate_image_preview(&path.to_string_lossy(), 96)?;

        assert_eq!(image::load_from_memory(&preview)?.dimensions(), (96, 24));
        Ok(())
    }

    #[test]
    fn webp_preview_decodes_directly_to_requested_dimensions() -> anyhow::Result<()> {
        let path =
            std::env::temp_dir().join(format!("fyler-webp-preview-{}.webp", uuid::Uuid::new_v4()));
        let encoded = webpx::EncoderConfig::new()
            .quality(90.0)
            .encode_rgb(&vec![90; 800 * 400 * 3], 800, 400, webpx::Unstoppable)
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        fs::write(&path, encoded)?;

        let preview = generate_image_preview(&path.to_string_lossy(), 96)?;
        assert_eq!(image::load_from_memory(&preview)?.dimensions(), (96, 48));

        let _ = fs::remove_file(path);
        Ok(())
    }

    #[test]
    fn preview_shows_grayscale_and_cmyk_photos_in_their_colors() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let sources = [
            ("gray.jpg", JpegColor::Luma, vec![180], [180, 180, 180]),
            (
                "cyan.jpg",
                JpegColor::Cmyk,
                vec![255, 0, 0, 0],
                [0, 255, 255],
            ),
            ("black.jpg", JpegColor::Cmyk, vec![0, 0, 0, 255], [0, 0, 0]),
        ];
        for (name, color, pixel, shown) in sources {
            let path = directory.path().join(name);
            fs::write(
                &path,
                encode_jpeg(&pixel.repeat(64 * 32), 64, 32, color, 95)?,
            )?;

            assert_preview_shows_the_exported_picture(&path)?;
            let preview = generate_image_preview(&path.to_string_lossy(), 32)?;
            for center in quadrant_centers(&image::load_from_memory(&preview)?.into_rgb8()) {
                assert!(
                    (0..3).all(|channel| center[channel].abs_diff(shown[channel]) <= 8),
                    "{name}: the preview shows {center:?} instead of {shown:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn a_preview_carries_the_profile_of_its_source() -> anyhow::Result<()> {
        let profile = ColorProfile::display_p3();
        let raster = Raster::new(64, 32, RasterColor::Rgb, quadrant_pixels());
        let folder = tempfile::tempdir()?;
        for (name, bytes) in [
            (
                "photo.jpg",
                encode_jpeg_file(raster.data(), 64, 32, 95, Some(&profile))?,
            ),
            ("picture.webp", encode_webp(&raster, 95, Some(&profile))?),
        ] {
            let path = folder.path().join(name);
            fs::write(&path, bytes)?;
            let preview = generate_image_preview(&path.to_string_lossy(), 32)?;
            assert_eq!(
                JpegSource::read(&preview)?.color_profile().as_ref(),
                Some(&profile),
                "{name}"
            );
        }
        Ok(())
    }
}
