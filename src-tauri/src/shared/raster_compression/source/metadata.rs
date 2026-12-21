use anyhow::{Context, Result};
use image::{ImageDecoder, ImageFormat, metadata::Orientation};

use super::limits::{read_source_file, validate_image_dimensions};
use super::webp::{webp_info, webp_orientation};
use super::{SourceReader, enter_image_decode, open_source_reader};

fn orientation_swaps_dimensions(orientation: Orientation) -> bool {
    matches!(
        orientation,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    )
}

/// The size an image has once turned, or had before: the same sides swap both ways.
pub(super) fn oriented_dimensions(dimensions: (u32, u32), orientation: Orientation) -> (u32, u32) {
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
        let bytes = read_source_file(path, reader.format())?;
        let info = webp_info(&bytes)?;
        return Ok(((info.width, info.height), webp_orientation(&bytes)?));
    }
    generic_image_metadata(reader)
}

/// Reads source dimensions in the turn of a decode, since it may read the whole file.
pub(crate) fn source_image_dimensions(path: &str) -> Result<(u32, u32)> {
    let _entry = enter_image_decode();
    let (dimensions, orientation) = source_image_metadata(path)?;
    Ok(oriented_dimensions(dimensions, orientation))
}
