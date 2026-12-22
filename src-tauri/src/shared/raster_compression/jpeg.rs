use anyhow::{Context, Result};
use jpeg_encoder::{ColorType, Encoder};

use super::{ColorProfile, Raster, RasterColor};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JpegColor {
    Luma,
    Rgb,
    /// Ink amounts, which a JPEG file stores inverted.
    Cmyk,
}

impl JpegColor {
    /// The color a JPEG stores a raster in, when it can: it has no place for alpha.
    pub(crate) fn of(color: RasterColor) -> Option<Self> {
        match color {
            RasterColor::Gray => Some(Self::Luma),
            RasterColor::Rgb => Some(Self::Rgb),
            RasterColor::Cmyk => Some(Self::Cmyk),
            RasterColor::GrayAlpha | RasterColor::Rgba => None,
        }
    }
}

/// Encodes an interleaved eight-bit raster as JPEG, for a container that says what it looks like.
pub(crate) fn encode_jpeg(
    data: &[u8],
    width: u32,
    height: u32,
    color: JpegColor,
    quality: u8,
) -> Result<Vec<u8>> {
    encode(data, (width, height), color, quality, None)
}

/// Encodes a raster as a JPEG that stands on its own, with the profile that describes it.
pub(crate) fn encode_jpeg_file(
    raster: &Raster,
    quality: u8,
    profile: Option<&ColorProfile>,
) -> Result<Vec<u8>> {
    let color = JpegColor::of(raster.color()).context("a JPEG cannot hold alpha")?;
    let dimensions = (raster.width(), raster.height());
    encode(raster.data(), dimensions, color, quality, profile)
}

/// The one encoder behind every JPEG. A quality outside its range is brought to the nearest end.
fn encode(
    samples: &[u8],
    (width, height): (u32, u32),
    color: JpegColor,
    quality: u8,
    profile: Option<&ColorProfile>,
) -> Result<Vec<u8>> {
    let color = match color {
        JpegColor::Luma => ColorType::Luma,
        JpegColor::Rgb => ColorType::Rgb,
        JpegColor::Cmyk => ColorType::CmykAsYcck,
    };
    let mut encoded = Vec::with_capacity((width as usize * height as usize) / 2);
    let mut encoder = Encoder::new(&mut encoded, quality.clamp(1, 100));
    if let Some(profile) = profile {
        encoder.add_icc_profile(profile.icc())?;
    }
    encoder.encode(samples, width as u16, height as u16, color)?;
    Ok(encoded)
}

#[cfg(test)]
mod tests {
    use super::{JpegColor, encode_jpeg};

    #[test]
    fn rgb_encoding_preserves_dimensions() -> anyhow::Result<()> {
        let encoded = encode_jpeg(&[128; 4 * 3 * 3], 4, 3, JpegColor::Rgb, 92)?;
        let decoded = image::load_from_memory(&encoded)?;

        assert_eq!((decoded.width(), decoded.height()), (4, 3));
        Ok(())
    }

    #[test]
    fn a_quality_outside_the_range_is_the_nearest_one_inside() -> anyhow::Result<()> {
        let samples: Vec<u8> = (0..16 * 16 * 3).map(|index| (index * 7) as u8).collect();
        let encoded = |quality| encode_jpeg(&samples, 16, 16, JpegColor::Rgb, quality);

        assert_eq!(encoded(0)?, encoded(1)?);
        assert_eq!(encoded(255)?, encoded(100)?);
        assert_ne!(encoded(1)?, encoded(100)?);
        Ok(())
    }
}
