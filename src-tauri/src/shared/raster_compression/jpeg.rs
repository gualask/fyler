use anyhow::Result;
use jpeg_encoder::{ColorType, Encoder};

use super::ColorProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JpegColor {
    Luma,
    Rgb,
    /// Ink amounts, which a JPEG file stores inverted.
    Cmyk,
}

/// Encodes an interleaved eight-bit raster as JPEG, for a container that says what it looks like.
pub(crate) fn encode_jpeg(
    data: &[u8],
    width: u32,
    height: u32,
    color: JpegColor,
    quality: u8,
) -> Result<Vec<u8>> {
    let color = match color {
        JpegColor::Luma => ColorType::Luma,
        JpegColor::Rgb => ColorType::Rgb,
        JpegColor::Cmyk => ColorType::CmykAsYcck,
    };
    encode(data, (width, height), color, quality, None)
}

/// Encodes RGB samples as a JPEG that stands on its own, with the profile that describes them.
pub(crate) fn encode_jpeg_file(
    rgb: &[u8],
    width: u32,
    height: u32,
    quality: u8,
    profile: Option<&ColorProfile>,
) -> Result<Vec<u8>> {
    encode(rgb, (width, height), ColorType::Rgb, quality, profile)
}

fn encode(
    samples: &[u8],
    (width, height): (u32, u32),
    color: ColorType,
    quality: u8,
    profile: Option<&ColorProfile>,
) -> Result<Vec<u8>> {
    let mut encoded = Vec::with_capacity((width as usize * height as usize) / 2);
    let mut encoder = Encoder::new(&mut encoded, quality);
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
}
