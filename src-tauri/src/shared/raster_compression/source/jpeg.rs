//! JPEG sources, which their decoder reduces while it reads them.

use anyhow::{Context, Result};
use image::{DynamicImage, GrayImage, RgbImage};

use super::metadata::oriented_dimensions;
use super::{DecodeEntry, LoadedImage, SourceImageDescriptor, SourceImageFormat};
use crate::shared::raster_compression::{
    ColorProfile, JpegSource, ProfiledSamples, Raster, RasterColor,
};

/// Decodes a JPEG into gray or RGB pixels, with the profile that describes them.
///
/// The profile of a gray or CMYK source cannot: its pixels are converted to sRGB instead.
fn decode_jpeg_pixels(
    source: JpegSource<'_>,
    profile: Option<&ColorProfile>,
    target: Option<(u32, u32)>,
) -> Result<(DynamicImage, Option<ColorProfile>)> {
    match source.color() {
        RasterColor::Gray => {
            let gray = into_image(source.decode(RasterColor::Gray, target)?)?;
            let shown = match profile {
                Some(profile) => profile.gray_as_srgb(gray)?,
                None => gray,
            };
            Ok((shown, None))
        }
        RasterColor::Cmyk => {
            let conversion = profile.and_then(|profile| profile.to_srgb(ProfiledSamples::Cmyk));
            let rgb = match conversion {
                Some(conversion) => {
                    let mut inks = source.decode(RasterColor::Cmyk, target)?;
                    inks.invert();
                    let samples = conversion.apply(inks.data())?;
                    Raster::new(inks.width(), inks.height(), RasterColor::Rgb, samples)
                }
                None => source.decode(RasterColor::Rgb, target)?,
            };
            Ok((into_image(rgb)?, None))
        }
        RasterColor::Rgb | RasterColor::Rgba | RasterColor::GrayAlpha => {
            let rgb = source.decode(RasterColor::Rgb, target)?;
            Ok((into_image(rgb)?, profile.cloned()))
        }
    }
}

/// Takes the pixels of a gray or RGB raster.
fn into_image(raster: Raster) -> Result<DynamicImage> {
    let (width, height, color) = (raster.width(), raster.height(), raster.color());
    let samples = raster.into_data();
    if color == RasterColor::Gray {
        GrayImage::from_raw(width, height, samples).map(DynamicImage::from)
    } else {
        RgbImage::from_raw(width, height, samples).map(DynamicImage::from)
    }
    .context("Failed to build the buffer of a decoded JPEG")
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
    let stored_profile = source.color_profile();
    let (mut image, color_profile) =
        decode_jpeg_pixels(source, stored_profile.as_ref(), stored_target)?;
    image.apply_orientation(orientation);

    let descriptor = SourceImageDescriptor {
        format: SourceImageFormat::Jpeg,
        has_alpha: false,
        width,
        height,
        color_profile,
        stored_profile,
    };
    Ok((image, descriptor, permit))
}
