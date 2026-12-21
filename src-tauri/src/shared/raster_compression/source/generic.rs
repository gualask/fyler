//! Sources of the other formats, which the `image` crate decodes.

use std::io::{BufRead, Seek};

use anyhow::{Context, Result};
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageReader, RgbImage, RgbaImage};

use super::limits::{MAX_RASTER_DECODE_BYTES, validate_image_dimensions};
use super::{DecodeEntry, LoadedImage, SourceImageDescriptor, source_format};
use crate::shared::raster_compression::{ColorProfile, ProfiledSamples, RasterColor};

/// Gives gray pixels the look their profile describes, which would be lost once they are RGB.
fn gray_as_srgb(image: DynamicImage, profile: &ColorProfile) -> Result<DynamicImage> {
    let (width, height) = image.dimensions();
    let converted = if image.color().has_alpha() {
        let Some(conversion) = profile.to_srgb(ProfiledSamples::GrayAlpha) else {
            return Ok(image);
        };
        let samples = conversion.apply(&image.into_luma_alpha8())?;
        RgbaImage::from_raw(width, height, samples).map(DynamicImage::from)
    } else {
        let Some(conversion) = profile.to_srgb(ProfiledSamples::Gray) else {
            return Ok(image);
        };
        let samples = conversion.apply(&image.into_luma8())?;
        RgbImage::from_raw(width, height, samples).map(DynamicImage::from)
    };
    converted.context("Failed to build the buffer of a converted image")
}

pub(super) fn load_generic_source_image<R: BufRead + Seek>(
    reader: ImageReader<R>,
    entry: DecodeEntry<'static>,
) -> Result<LoadedImage> {
    let format = reader.format();
    let mut decoder = reader
        .into_decoder()
        .context("Failed to initialize image decoder")?;
    let declared_dimensions = decoder.dimensions();
    validate_image_dimensions(declared_dimensions.0, declared_dimensions.1)?;
    anyhow::ensure!(
        decoder.total_bytes() <= MAX_RASTER_DECODE_BYTES,
        "Decoded image exceeds the supported memory limit"
    );
    let orientation = decoder
        .orientation()
        .context("Failed to read image orientation")?;
    let icc = decoder.icc_profile().ok().flatten();
    let permit = entry.admit_decoded(
        declared_dimensions.0,
        declared_dimensions.1,
        decoder.total_bytes(),
    );
    let mut image = DynamicImage::from_decoder(decoder).context("Failed to decode image")?;
    let color_profile = if image.color().has_color() {
        icc.and_then(|icc| ColorProfile::read(icc, RasterColor::Rgb))
    } else {
        if let Some(profile) = icc.and_then(|icc| ColorProfile::read(icc, RasterColor::Gray)) {
            image = gray_as_srgb(image, &profile)?;
        }
        None
    };
    image.apply_orientation(orientation);
    let (width, height) = image.dimensions();
    validate_image_dimensions(width, height)?;

    let descriptor = SourceImageDescriptor {
        format: source_format(format),
        has_alpha: image.color().has_alpha(),
        width,
        height,
        color_profile,
    };
    Ok((image, descriptor, permit))
}
