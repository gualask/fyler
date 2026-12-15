use std::fs::File;
use std::io::BufReader;

use anyhow::{Context, Result};
use image::metadata::Orientation;
use image::{DynamicImage, RgbImage, RgbaImage};
use jpeg_decoder::{Decoder as JpegDecoder, PixelFormat};

use super::source::{
    SourceImageFormat, exif_orientation, image_decode_guard, load_source_image_unlocked,
    read_webp_bytes, source_image_format, validate_image_dimensions,
    validate_source_image_file_size, webp_orientation,
};
use super::{
    JpegColor, MAX_RASTER_DECODE_BYTES, Raster, encode_jpeg, flatten_to_white_rgb,
    validate_raster_layout,
};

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

fn grayscale_to_rgb(data: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(data.len().saturating_mul(3));
    for value in data {
        rgb.extend_from_slice(&[*value, *value, *value]);
    }
    rgb
}

fn cmyk_to_rgb(data: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(data.len().saturating_sub(data.len() / 4));
    let (pixels, _) = data.as_chunks::<4>();
    for pixel in pixels {
        let inverse_black = u16::from(255 - pixel[3]);
        let convert =
            |channel: u8| (((u16::from(255 - channel) * inverse_black) + 127) / 255) as u8;
        rgb.extend_from_slice(&[convert(pixel[0]), convert(pixel[1]), convert(pixel[2])]);
    }
    rgb
}

fn jpeg_pixels_to_rgb(
    data: Vec<u8>,
    width: u32,
    height: u32,
    format: PixelFormat,
) -> Result<RgbImage> {
    let rgb = match format {
        PixelFormat::L8 => grayscale_to_rgb(&data),
        PixelFormat::RGB24 => data,
        PixelFormat::CMYK32 => cmyk_to_rgb(&data),
        PixelFormat::L16 => anyhow::bail!("16-bit grayscale JPEG previews are not supported"),
    };
    RgbImage::from_raw(width, height, rgb).context("create decoded JPEG preview")
}

/// Turns decoded pixels the way the source's metadata asks, as the full decode does.
fn oriented(image: RgbImage, orientation: Orientation) -> RgbImage {
    let mut image = DynamicImage::ImageRgb8(image);
    image.apply_orientation(orientation);
    image.into_rgb8()
}

fn decode_jpeg_at_native_scale(
    path: &str,
    max_long_side: u32,
) -> Result<(RgbImage, (u32, u32), Orientation)> {
    validate_source_image_file_size(path)?;
    let file = File::open(path).context("open JPEG preview")?;
    let mut decoder = JpegDecoder::new(BufReader::new(file));
    decoder.set_max_decoding_buffer_size(MAX_RASTER_DECODE_BYTES as usize);
    decoder.read_info().context("read JPEG preview metadata")?;
    let source = decoder.info().context("JPEG preview metadata missing")?;
    let source_dimensions = (u32::from(source.width), u32::from(source.height));
    validate_image_dimensions(source_dimensions.0, source_dimensions.1)?;
    let target = target_dimensions(source_dimensions.0, source_dimensions.1, max_long_side);
    if target != source_dimensions {
        decoder
            .scale(
                target.0.min(u32::from(u16::MAX)) as u16,
                target.1.min(u32::from(u16::MAX)) as u16,
            )
            .context("scale JPEG while decoding preview")?;
    }

    let data = decoder.decode().context("decode JPEG preview")?;
    let decoded = decoder.info().context("decoded JPEG metadata missing")?;
    let dimensions = (u32::from(decoded.width), u32::from(decoded.height));
    validate_raster_layout(
        dimensions.0,
        dimensions.1,
        decoded.pixel_format.pixel_bytes(),
    )?;
    let image = jpeg_pixels_to_rgb(data, dimensions.0, dimensions.1, decoded.pixel_format)?;
    Ok((image, target, exif_orientation(decoder.exif_data())))
}

fn decode_jpeg_preview(path: &str, max_long_side: u32) -> Result<RgbImage> {
    let (image, target, orientation) = decode_jpeg_at_native_scale(path, max_long_side)?;
    Ok(oriented(resize_rgb(image, target)?, orientation))
}

fn decode_webp_preview(path: &str, max_long_side: u32) -> Result<RgbImage> {
    let bytes = read_webp_bytes(path)?;
    let info = webpx::ImageInfo::from_webp(&bytes).map_err(|error| anyhow::anyhow!("{error}"))?;
    validate_image_dimensions(info.width, info.height)?;
    let target = target_dimensions(info.width, info.height, max_long_side);
    let decoder = webpx::Decoder::new(&bytes)
        .map_err(|error| anyhow::anyhow!("{error}"))?
        .scale(target.0, target.1);

    let image = if info.has_alpha {
        let (pixels, width, height) = decoder
            .decode_rgba_raw()
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        let rgba =
            RgbaImage::from_raw(width, height, pixels).context("create decoded WebP preview")?;
        DynamicImage::ImageRgba8(rgba)
    } else {
        let (pixels, width, height) = decoder
            .decode_rgb_raw()
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        let rgb =
            RgbImage::from_raw(width, height, pixels).context("create decoded WebP preview")?;
        DynamicImage::ImageRgb8(rgb)
    };
    validate_raster_layout(
        image.width(),
        image.height(),
        if info.has_alpha { 4 } else { 3 },
    )?;
    Ok(oriented(
        flatten_to_white_rgb(image),
        webp_orientation(&bytes)?,
    ))
}

fn decode_generic_preview(path: &str, max_long_side: u32) -> Result<RgbImage> {
    let (image, descriptor) = load_source_image_unlocked(path)?;
    let target = target_dimensions(descriptor.width, descriptor.height, max_long_side);
    resize_rgb(flatten_to_white_rgb(image), target)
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
    let _guard = image_decode_guard();
    let rgb = match source_image_format(path)? {
        SourceImageFormat::Jpeg => decode_jpeg_preview(path, max_long_side)
            .or_else(|_| decode_generic_preview(path, max_long_side))?,
        SourceImageFormat::WebP => decode_webp_preview(path, max_long_side)?,
        _ => decode_generic_preview(path, max_long_side)?,
    };
    encode_jpeg(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        JpegColor::Rgb,
        IMAGE_PREVIEW_JPEG_QUALITY,
    )
    .context("encode image preview")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use image::{GenericImageView, RgbImage};

    use super::{
        cmyk_to_rgb, decode_jpeg_at_native_scale, generate_image_preview, grayscale_to_rgb,
    };
    use crate::shared::raster_compression::{
        JpegColor, encode_jpeg, source_image_dimensions, with_source_image,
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
        let exported = with_source_image(&path, |image, _| Ok(image.into_rgb8()))?;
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
    fn jpeg_preview_uses_native_decoder_reduction_before_exact_resize() -> anyhow::Result<()> {
        let path =
            std::env::temp_dir().join(format!("fyler-jpeg-preview-{}.jpg", uuid::Uuid::new_v4()));
        let encoded = encode_jpeg(&vec![128; 3200 * 800 * 3], 3200, 800, JpegColor::Rgb, 90)?;
        fs::write(&path, encoded)?;

        let (decoded, target, _) = decode_jpeg_at_native_scale(&path.to_string_lossy(), 96)?;
        assert_eq!(target, (96, 24));
        assert_eq!(decoded.dimensions(), (400, 100));
        let preview = generate_image_preview(&path.to_string_lossy(), 96)?;
        assert_eq!(image::load_from_memory(&preview)?.dimensions(), (96, 24));

        let _ = fs::remove_file(path);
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
    fn jpeg_preview_normalizes_grayscale_and_cmyk_pixels_to_rgb() {
        assert_eq!(
            grayscale_to_rgb(&[0, 128, 255]),
            [0, 0, 0, 128, 128, 128, 255, 255, 255]
        );
        assert_eq!(cmyk_to_rgb(&[0, 0, 0, 0]), [255, 255, 255]);
        assert_eq!(cmyk_to_rgb(&[255, 0, 0, 0]), [0, 255, 255]);
        assert_eq!(cmyk_to_rgb(&[0, 0, 0, 255]), [0, 0, 0]);
    }
}
