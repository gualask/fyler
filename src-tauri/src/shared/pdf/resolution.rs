//! When the image of a page has more pixels than its page shows, and how many it is reduced to.

const POINTS_PER_INCH: f64 = 72.0;

/// How far an image can be over the resolution asked for and still keep its pixels. Reducing one
/// that is only just over it would soften the picture to save next to nothing.
const TOLERATED_EXCESS_DPI: f64 = 25.0;

/// The resolution an image has where a page draws it, on the side where it has the least.
pub(crate) fn effective_dpi(
    (width_px, height_px): (u32, u32),
    (width_pt, height_pt): (f64, f64),
) -> Option<f64> {
    (width_pt > 0.0 && height_pt > 0.0).then(|| {
        let horizontal = f64::from(width_px) * POINTS_PER_INCH / width_pt;
        let vertical = f64::from(height_px) * POINTS_PER_INCH / height_pt;
        horizontal.min(vertical)
    })
}

/// The size that brings an image from `effective_dpi` down to `target_dpi`, when it is far enough
/// over it.
///
/// The rule is the same for an image file that becomes part of a page and for an image that is
/// already inside a PDF.
pub(super) fn reduced_size(
    (width_px, height_px): (u32, u32),
    effective_dpi: f64,
    target_dpi: u16,
) -> Option<(u32, u32)> {
    let target_dpi = f64::from(target_dpi);
    (effective_dpi > target_dpi + TOLERATED_EXCESS_DPI).then(|| {
        let scale = target_dpi / effective_dpi;
        let reduced = |side| ((f64::from(side) * scale).round() as u32).max(1);
        (reduced(width_px), reduced(height_px))
    })
}

#[cfg(test)]
mod tests {
    use super::{effective_dpi, reduced_size};

    /// A square drawn ten inches wide: a tenth of its pixels is its resolution.
    fn reduced_side(side_px: u32, target_dpi: u16) -> Option<u32> {
        let dpi = effective_dpi((side_px, side_px), (720.0, 720.0)).expect("it is drawn");
        reduced_size((side_px, side_px), dpi, target_dpi).map(|(width, _)| width)
    }

    #[test]
    fn an_image_is_reduced_to_the_target_only_when_it_is_clearly_over_it() {
        for (target_dpi, kept, reduced, side) in [
            (220, 2450, 2460, 2200),
            (170, 1950, 1960, 1700),
            (120, 1450, 1460, 1200),
        ] {
            assert_eq!(reduced_side(kept, target_dpi), None);
            assert_eq!(reduced_side(reduced, target_dpi), Some(side));
        }
    }

    #[test]
    fn the_side_with_the_least_resolution_decides() {
        assert_eq!(effective_dpi((3000, 1000), (720.0, 720.0)), Some(100.0));
        assert_eq!(effective_dpi((3000, 1000), (720.0, 0.0)), None);
    }
}
