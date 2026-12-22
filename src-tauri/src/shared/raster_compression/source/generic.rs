//! Sources of the other formats, which the `image` crate decodes.

use std::io::{BufRead, Seek};

use anyhow::{Context, Result};
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageReader};

use super::limits::{MAX_RASTER_DECODE_BYTES, validate_image_dimensions};
use super::{DecodeEntry, LoadedImage, SourceImageDescriptor, source_format};
use crate::shared::raster_compression::{ColorProfile, RasterColor};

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
    let is_gray = !image.color().has_color();
    let stored_color = if is_gray {
        RasterColor::Gray
    } else {
        RasterColor::Rgb
    };
    let stored_profile = icc.and_then(|icc| ColorProfile::read(icc, stored_color));
    let color_profile = match &stored_profile {
        Some(profile) if is_gray => {
            image = profile.gray_as_srgb(image)?;
            None
        }
        profile => profile.clone(),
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
        stored_profile,
    };
    Ok((image, descriptor, permit))
}
