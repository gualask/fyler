use std::collections::HashMap;

use super::OptimizationOptions;
use super::analysis::ImageUsage;
use super::candidate::{ImageCandidate, SourceEncoding};
use crate::shared::raster_compression;
use crate::shared::raster_compression::AUTOMATIC_LOSSY_QUALITY;

const AUTO_DPI_HYSTERESIS: f32 = 25.0;
const MIN_LONG_SIDE_PX: u32 = 256;
const MIN_AUTO_JPEG_SOURCE_BYTES: usize = 128 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Concrete optimization plan for a single image candidate, which comes out as a JPEG.
pub struct OptimizationPlan {
    /// Resize target (in pixels) before re-encoding.
    pub resize_to: Option<(u32, u32)>,
    pub jpeg_quality: u8,
}

/// Builds a plan for a candidate, unless the options leave it as it is.
pub fn build_plan(
    candidate: &ImageCandidate,
    usages: Option<&[ImageUsage]>,
    opts: &OptimizationOptions,
) -> Option<OptimizationPlan> {
    let resize_to = choose_resize(candidate, usages, opts);
    let jpeg_quality = choose_jpeg_quality(candidate, opts, resize_to.is_some())?;

    Some(OptimizationPlan {
        resize_to,
        jpeg_quality,
    })
}

/// Returns true when rewriting is not worth it (insufficient size reduction).
pub fn should_keep_original(original_size: usize, rewritten_size: usize) -> bool {
    raster_compression::should_keep_original(original_size, rewritten_size)
}

fn choose_resize(
    candidate: &ImageCandidate,
    usages: Option<&[ImageUsage]>,
    opts: &OptimizationOptions,
) -> Option<(u32, u32)> {
    let chosen = resize_by_target_dpi(candidate, usages, opts.target_dpi.map(f32::from))?;

    let original_area = u64::from(candidate.width) * u64::from(candidate.height);
    let next_area = u64::from(chosen.0) * u64::from(chosen.1);
    if next_area >= original_area {
        return None;
    }

    if chosen.0.max(chosen.1) < MIN_LONG_SIDE_PX {
        return None;
    }

    Some(chosen)
}

fn resize_by_target_dpi(
    candidate: &ImageCandidate,
    usages: Option<&[ImageUsage]>,
    target_dpi: Option<f32>,
) -> Option<(u32, u32)> {
    let target_dpi = target_dpi?;
    let usages = usages?;
    let effective_dpi = usages
        .iter()
        .filter_map(|usage| effective_dpi(candidate, usage))
        .reduce(f32::min)?;

    if effective_dpi <= target_dpi + AUTO_DPI_HYSTERESIS {
        return None;
    }

    let scale = target_dpi / effective_dpi;
    Some((
        ((candidate.width as f32 * scale).round() as u32).max(1),
        ((candidate.height as f32 * scale).round() as u32).max(1),
    ))
}

fn effective_dpi(candidate: &ImageCandidate, usage: &ImageUsage) -> Option<f32> {
    let draw_width_in = usage.drawn_width_pt / 72.0;
    let draw_height_in = usage.drawn_height_pt / 72.0;
    if draw_width_in <= 0.0 || draw_height_in <= 0.0 {
        return None;
    }

    let dpi_x = candidate.width as f32 / draw_width_in;
    let dpi_y = candidate.height as f32 / draw_height_in;
    Some(dpi_x.min(dpi_y))
}

/// A quality asked for applies to every image. A resolution alone reencodes, at the automatic
/// quality, the images it resizes and the large ones stored as raw samples.
fn choose_jpeg_quality(
    candidate: &ImageCandidate,
    opts: &OptimizationOptions,
    is_resized: bool,
) -> Option<u8> {
    let is_automatic = opts.target_dpi.is_some() && (is_resized || should_auto_jpeg_raw(candidate));
    opts.jpeg_quality
        .or(is_automatic.then_some(AUTOMATIC_LOSSY_QUALITY))
}

fn should_auto_jpeg_raw(candidate: &ImageCandidate) -> bool {
    matches!(candidate.source_encoding, SourceEncoding::Raw)
        && candidate.original_size >= MIN_AUTO_JPEG_SOURCE_BYTES
        && candidate.width.max(candidate.height) >= MIN_LONG_SIDE_PX
}

/// Returns the usage slice for a candidate (if present).
pub fn usages_for<'a>(
    usages: &'a HashMap<lopdf::ObjectId, Vec<ImageUsage>>,
    candidate: &ImageCandidate,
) -> Option<&'a [ImageUsage]> {
    usages.get(&candidate.object_id).map(Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::{ImageCandidate, OptimizationOptions, choose_jpeg_quality};
    use crate::shared::pdf::optimization::candidate::{SourceEncoding, SupportedColorSpace};

    fn candidate() -> ImageCandidate {
        ImageCandidate {
            object_id: (1, 0),
            width: 2_000,
            height: 1_000,
            color_space: SupportedColorSpace::Rgb,
            source_encoding: SourceEncoding::Jpeg,
            original_size: 200_000,
            soft_mask: None,
        }
    }

    #[test]
    fn automatic_reencoding_uses_shared_quality_92() {
        assert_eq!(
            choose_jpeg_quality(
                &candidate(),
                &OptimizationOptions {
                    jpeg_quality: None,
                    target_dpi: Some(170),
                },
                true,
            ),
            Some(92)
        );
    }

    #[test]
    fn manual_quality_remains_an_explicit_override() {
        assert_eq!(
            choose_jpeg_quality(
                &candidate(),
                &OptimizationOptions {
                    jpeg_quality: Some(85),
                    target_dpi: Some(170),
                },
                true,
            ),
            Some(85)
        );
    }
}
