//! How large a source image can be, as a file and once decoded.

use anyhow::{Context, Result};
use image::{ImageFormat, Limits};

use crate::shared::raster_compression::RasterColor;

pub(crate) const MAX_IMAGE_DIMENSION: u32 = 32_768;
const MAX_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;
const MAX_SOURCE_IMAGE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_WEBP_INPUT_BYTES: u64 = 64 * 1024 * 1024;
pub(crate) const MAX_RASTER_DECODE_BYTES: u64 = 256 * 1024 * 1024;

/// The largest encoded source that is read. A format not known yet has the widest limit.
pub(crate) fn max_source_image_bytes(format: Option<ImageFormat>) -> u64 {
    if format == Some(ImageFormat::WebP) {
        MAX_WEBP_INPUT_BYTES
    } else {
        MAX_SOURCE_IMAGE_BYTES
    }
}

pub(super) fn validate_source_byte_size(byte_size: u64, format: Option<ImageFormat>) -> Result<()> {
    anyhow::ensure!(
        byte_size <= max_source_image_bytes(format),
        "Image input exceeds the supported size limit"
    );
    Ok(())
}

pub(super) fn validate_source_file_size(path: &str, format: Option<ImageFormat>) -> Result<()> {
    let metadata = std::fs::metadata(path).context("Failed to inspect image")?;
    validate_source_byte_size(metadata.len(), format)
}

/// Reads a whole source file, unless it is over the limit of its format.
pub(super) fn read_source_file(path: &str, format: Option<ImageFormat>) -> Result<Vec<u8>> {
    validate_source_file_size(path, format)?;
    std::fs::read(path).context("Failed to read image")
}

pub(crate) fn validate_image_dimensions(width: u32, height: u32) -> Result<()> {
    anyhow::ensure!(width > 0 && height > 0, "Image has invalid dimensions");
    anyhow::ensure!(
        width <= MAX_IMAGE_DIMENSION && height <= MAX_IMAGE_DIMENSION,
        "Image dimensions exceed the supported limit"
    );
    anyhow::ensure!(
        u64::from(width).saturating_mul(u64::from(height)) <= MAX_IMAGE_PIXELS,
        "Image pixel count exceeds the supported limit"
    );
    Ok(())
}

/// Checks the size of a raster before its pixels are held in memory.
pub(crate) fn validate_raster_layout(width: u32, height: u32, color: RasterColor) -> Result<()> {
    validate_image_dimensions(width, height)?;
    let decoded_bytes = u64::from(width)
        .saturating_mul(u64::from(height))
        .saturating_mul(u64::try_from(color.components()).unwrap_or(u64::MAX));
    anyhow::ensure!(
        decoded_bytes <= MAX_RASTER_DECODE_BYTES,
        "Decoded raster exceeds the supported memory limit"
    );
    Ok(())
}

/// The same limits, for the decoders of the `image` crate.
pub(super) fn image_decode_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_RASTER_DECODE_BYTES);
    limits
}

#[cfg(test)]
mod tests {
    use image::ImageFormat;

    use super::{
        MAX_SOURCE_IMAGE_BYTES, MAX_WEBP_INPUT_BYTES, validate_image_dimensions,
        validate_source_byte_size,
    };

    #[test]
    fn image_dimensions_enforce_both_axis_and_pixel_budgets() {
        assert!(validate_image_dimensions(8_000, 8_000).is_ok());
        assert!(validate_image_dimensions(0, 100).is_err());
        assert!(validate_image_dimensions(32_769, 1).is_err());
        assert!(validate_image_dimensions(16_384, 16_384).is_err());
    }

    #[test]
    fn source_byte_limits_are_format_specific_and_exact() {
        for (format, limit) in [
            (None, MAX_SOURCE_IMAGE_BYTES),
            (Some(ImageFormat::Jpeg), MAX_SOURCE_IMAGE_BYTES),
            (Some(ImageFormat::WebP), MAX_WEBP_INPUT_BYTES),
        ] {
            assert!(validate_source_byte_size(limit, format).is_ok());
            assert!(validate_source_byte_size(limit + 1, format).is_err());
        }
    }
}
