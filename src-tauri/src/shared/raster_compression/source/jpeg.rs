//! JPEG sources, which their decoder reduces while it reads them.

use anyhow::{Context, Result};
use image::{DynamicImage, RgbImage};

use super::metadata::oriented_dimensions;
use super::{DecodeEntry, LoadedImage, SourceImageDescriptor, SourceImageFormat};
use crate::shared::raster_compression::{
    ColorProfile, JpegSource, ProfiledSamples, Raster, RasterColor,
};

/// Decodes a JPEG into RGB samples, with the profile that describes them.
///
/// The profile of a gray or CMYK source cannot: its samples are converted to sRGB instead.
fn decode_jpeg_as_rgb(
    source: JpegSource<'_>,
    target: Option<(u32, u32)>,
) -> Result<(Raster, Option<ColorProfile>)> {
    let color = source.color();
    let profile = source.color_profile();
    let samples = match color {
        RasterColor::Gray => ProfiledSamples::Gray,
        RasterColor::Cmyk => ProfiledSamples::Cmyk,
        RasterColor::Rgb | RasterColor::Rgba => {
            return Ok((source.decode(RasterColor::Rgb, target)?, profile));
        }
    };
    let Some(conversion) = profile.and_then(|profile| profile.to_srgb(samples)) else {
        return Ok((source.decode(RasterColor::Rgb, target)?, None));
    };
    let mut raster = source.decode(color, target)?;
    if color == RasterColor::Cmyk {
        raster.invert();
    }
    let rgb = conversion.apply(raster.data())?;
    Ok((
        Raster::new(raster.width(), raster.height(), RasterColor::Rgb, rgb),
        None,
    ))
}

/// Loads a JPEG, reduced during the decode as far as `target` allows.
pub(super) fn load_jpeg_source_image(
    bytes: &[u8],
    entry: DecodeEntry<'static>,
    target: impl FnOnce(u32, u32) -> Option<(u32, u32)>,
) -> Result<LoadedImage> {
    let source = JpegSource::read(bytes)?;
    let orientation = source.orientation();
    let (width, height) = oriented_dimensions(source.dimensions(), orientation);
    let stored_target =
        target(width, height).map(|target| oriented_dimensions(target, orientation));

    let (width_in_memory, height_in_memory) = source.dimensions_in_memory(stored_target);
    let permit = entry.admit(width_in_memory, height_in_memory);
    let (raster, color_profile) = decode_jpeg_as_rgb(source, stored_target)?;
    let rgb = RgbImage::from_raw(raster.width(), raster.height(), raster.into_data())
        .context("Failed to build RGB buffer for JPEG decode")?;
    let mut image = DynamicImage::ImageRgb8(rgb);
    image.apply_orientation(orientation);

    let descriptor = SourceImageDescriptor {
        format: SourceImageFormat::Jpeg,
        has_alpha: false,
        width,
        height,
        color_profile,
    };
    Ok((image, descriptor, permit))
}
