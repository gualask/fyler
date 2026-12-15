use anyhow::{Context, Result};
use image::{metadata::Orientation, ImageDecoder, ImageFormat};

use super::{
    image_decode_guard, open_source_reader, read_webp_bytes, validate_image_dimensions,
    SourceReader,
};

pub(super) fn webp_dimensions_and_bytes(path: &str) -> Result<((u32, u32), Vec<u8>)> {
    let bytes = read_webp_bytes(path)?;
    let info = webpx::ImageInfo::from_webp(&bytes).map_err(|error| anyhow::anyhow!("{error}"))?;
    validate_image_dimensions(info.width, info.height)?;
    Ok(((info.width, info.height), bytes))
}

fn orientation_swaps_dimensions(orientation: Orientation) -> bool {
    matches!(
        orientation,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    )
}

fn oriented_dimensions(dimensions: (u32, u32), orientation: Orientation) -> (u32, u32) {
    if orientation_swaps_dimensions(orientation) {
        (dimensions.1, dimensions.0)
    } else {
        dimensions
    }
}

/// Reads the transform an EXIF block asks for; a source without one asks for none.
pub(crate) fn exif_orientation(exif: Option<&[u8]>) -> Orientation {
    exif.and_then(Orientation::from_exif_chunk)
        .unwrap_or(Orientation::NoTransforms)
}

pub(crate) fn webp_orientation(bytes: &[u8]) -> Result<Orientation> {
    let exif = webpx::get_exif(bytes)
        .map_err(|error| anyhow::anyhow!("failed to read WebP EXIF metadata: {error}"))?;
    Ok(exif_orientation(exif.as_deref()))
}

fn generic_image_metadata(reader: SourceReader) -> Result<((u32, u32), Orientation)> {
    let mut decoder = reader
        .into_decoder()
        .context("Failed to initialize image decoder")?;
    let dimensions = decoder.dimensions();
    validate_image_dimensions(dimensions.0, dimensions.1)?;
    let orientation = decoder
        .orientation()
        .context("Failed to read image orientation")?;
    Ok((dimensions, orientation))
}

fn source_image_metadata(path: &str) -> Result<((u32, u32), Orientation)> {
    let reader = open_source_reader(path)?;
    if reader.format() == Some(ImageFormat::WebP) {
        let (dimensions, bytes) = webp_dimensions_and_bytes(path)?;
        return Ok((dimensions, webp_orientation(&bytes)?));
    }
    generic_image_metadata(reader)
}

/// Reads source dimensions under the same resource gate used by full image decodes.
pub(crate) fn source_image_dimensions(path: &str) -> Result<(u32, u32)> {
    let _guard = image_decode_guard();
    let (dimensions, orientation) = source_image_metadata(path)?;
    Ok(oriented_dimensions(dimensions, orientation))
}

/// Reports whether decoding must apply a metadata transform before user edits.
pub(crate) fn source_image_requires_orientation(path: &str) -> Result<bool> {
    let _guard = image_decode_guard();
    Ok(source_image_metadata(path)?.1 != Orientation::NoTransforms)
}
