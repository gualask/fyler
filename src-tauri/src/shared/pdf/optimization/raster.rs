use anyhow::Result;
use lopdf::Stream;

use crate::shared::raster_compression::{Raster, decode_jpeg as decode_jpeg_bytes};

use super::candidate::{ImageCandidate, SoftMask, SourceEncoding, SupportedColorSpace};
use super::hidden_pixels::spread_visible_colors;

/// Decodes an embedded PDF image stream into a workflow-neutral raster.
pub fn decode_raster(
    stream: &Stream,
    candidate: &ImageCandidate,
    resize_to: Option<(u32, u32)>,
) -> Result<Raster> {
    match candidate.source_encoding {
        SourceEncoding::Raw => decode_raw(stream, candidate),
        SourceEncoding::Jpeg => decode_jpeg_stream(stream, candidate, resize_to),
    }
}

/// Decodes an image that a soft mask shows in part, for an output that mixes neighboring pixels.
///
/// It comes at full size: a reduced decode would already mix the hidden pixels with the others.
pub fn decode_masked_raster(
    stream: &Stream,
    candidate: &ImageCandidate,
    (mask_stream, mask): (&Stream, SoftMask),
) -> Result<Raster> {
    let mask = decode_raster(
        mask_stream,
        &ImageCandidate {
            object_id: mask.object_id,
            color_space: SupportedColorSpace::Gray,
            source_encoding: mask.source_encoding,
            original_size: mask_stream.content.len(),
            soft_mask: None,
            ..*candidate
        },
        None,
    )?;
    let raster = decode_raster(stream, candidate, None)?;
    anyhow::ensure!(
        (raster.width(), raster.height()) == (mask.width(), mask.height()),
        "the soft mask has another size"
    );
    Ok(spread_visible_colors(raster, mask.data()))
}

fn decode_raw(stream: &Stream, candidate: &ImageCandidate) -> Result<Raster> {
    let color = candidate.color_space.raster_color();
    let expected_len = candidate.width as usize * candidate.height as usize * color.components();
    // The limit also holds before the row filters of a PNG are undone, which take a byte per row.
    let raw = stream.get_plain_content_with_limit(expected_len + candidate.height as usize)?;
    if raw.len() != expected_len {
        anyhow::bail!("decoded raster length mismatch");
    }

    Ok(Raster::new(candidate.width, candidate.height, color, raw))
}

fn decode_jpeg_stream(
    stream: &Stream,
    candidate: &ImageCandidate,
    resize_to: Option<(u32, u32)>,
) -> Result<Raster> {
    decode_jpeg_bytes(
        &stream.content,
        candidate.color_space.raster_color(),
        resize_to,
    )
}
