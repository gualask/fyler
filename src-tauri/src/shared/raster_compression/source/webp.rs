//! WebP sources, which have a decoder and metadata of their own.

use anyhow::{Context, Result};
use image::{
    DynamicImage, GenericImageView, ImageFormat, RgbImage, RgbaImage, metadata::Orientation,
};

use super::limits::{read_source_file, validate_image_dimensions};
use super::metadata::{exif_orientation, oriented_dimensions};
use super::{DecodeEntry, LoadedImage, SourceImageDescriptor, SourceImageFormat};
use crate::shared::raster_compression::{ColorProfile, RasterColor};

/// The pictures in memory while a frame is decoded: the two the decoder draws on, and the result.
const ANIMATION_CANVASES: u64 = 3;

/// Reads the header of a WebP whose size is within the supported limits.
pub(super) fn webp_info(bytes: &[u8]) -> Result<webpx::ImageInfo> {
    let info = webpx::ImageInfo::from_webp(bytes)
        .map_err(|error| anyhow::anyhow!("failed to inspect WebP: {error}"))?;
    validate_image_dimensions(info.width, info.height)?;
    Ok(info)
}

pub(super) fn webp_orientation(bytes: &[u8]) -> Result<Orientation> {
    let exif = webpx::get_exif(bytes)
        .map_err(|error| anyhow::anyhow!("failed to read WebP EXIF metadata: {error}"))?;
    Ok(exif_orientation(exif.as_deref()))
}

/// Reads the profile of a WebP, whose samples are always RGB.
fn webp_color_profile(bytes: &[u8]) -> Option<ColorProfile> {
    ColorProfile::read(
        webpx::get_icc_profile(bytes).ok().flatten()?,
        RasterColor::Rgb,
    )
}

/// Decodes the pixels as they are stored, at `size` when there is one.
fn decode_webp(bytes: &[u8], has_alpha: bool, size: Option<(u32, u32)>) -> Result<DynamicImage> {
    let mut decoder = webpx::Decoder::new(bytes).map_err(|error| anyhow::anyhow!("{error}"))?;
    if let Some((width, height)) = size {
        decoder = decoder.scale(width, height);
    }
    let image = if has_alpha {
        let (pixels, width, height) = decoder
            .decode_rgba_raw()
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        RgbaImage::from_raw(width, height, pixels).map(DynamicImage::from)
    } else {
        let (pixels, width, height) = decoder
            .decode_rgb_raw()
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        RgbImage::from_raw(width, height, pixels).map(DynamicImage::from)
    };
    image.context("Failed to build the buffer of a decoded WebP")
}

/// Decodes the first picture of an animated WebP, at its full size.
fn decode_first_frame(bytes: &[u8]) -> Result<DynamicImage> {
    let mut decoder = webpx::AnimationDecoder::with_options_limits(
        bytes,
        webpx::ColorMode::Rgba,
        false,
        // The size of the picture is checked already, and the others are never decoded.
        &webpx::Limits::none(),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))?;
    let frame = decoder
        .next_frame()
        .map_err(|error| anyhow::anyhow!("{error}"))?
        .context("The animated WebP holds no picture")?;
    RgbaImage::from_raw(frame.width, frame.height, frame.data)
        .map(DynamicImage::from)
        .context("Failed to build the buffer of a decoded WebP")
}

/// Loads a WebP, at the very size `target` gives when it gives one. An animated one gives its first
/// picture, always at its full size.
pub(super) fn load_webp_source_image(
    bytes: &[u8],
    entry: DecodeEntry<'static>,
    target: impl FnOnce(u32, u32) -> Option<(u32, u32)>,
) -> Result<LoadedImage> {
    let info = webp_info(bytes)?;
    let orientation = webp_orientation(bytes)?;
    let stored = (info.width, info.height);
    let (width, height) = oriented_dimensions(stored, orientation);
    let stored_target = target(width, height)
        .filter(|_| !info.has_animation)
        .map(|target| oriented_dimensions(target, orientation));

    let decoded_bytes = if info.has_animation {
        ANIMATION_CANVASES * RasterColor::Rgba.byte_size(info.width, info.height)
    } else {
        0
    };
    let permit = entry.admit_decoded(info.width, info.height, decoded_bytes);
    let mut image = if info.has_animation {
        decode_first_frame(bytes)?
    } else {
        decode_webp(bytes, info.has_alpha, stored_target)?
    };
    anyhow::ensure!(
        image.dimensions() == stored_target.unwrap_or(stored),
        "Decoded WebP dimensions differ from the expected ones"
    );
    image.apply_orientation(orientation);

    let profile = webp_color_profile(bytes);
    let descriptor = SourceImageDescriptor {
        format: SourceImageFormat::WebP,
        has_alpha: image.color().has_alpha(),
        width,
        height,
        color_profile: profile.clone(),
        stored_profile: profile,
    };
    Ok((image, descriptor, permit))
}

/// Loads a WebP file at the very size `target` gives, reduced by its decoder: quicker than a
/// resize, but less exact. An animated one comes at its full size.
pub(crate) fn load_reduced_webp(
    path: &str,
    entry: DecodeEntry<'static>,
    target: impl FnOnce(u32, u32) -> (u32, u32),
) -> Result<LoadedImage> {
    let bytes = read_source_file(path, Some(ImageFormat::WebP))?;
    load_webp_source_image(&bytes, entry, |width, height| Some(target(width, height)))
}
