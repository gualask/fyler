use serde::{Deserialize, Serialize};

pub(crate) const AUTOMATIC_LOSSY_QUALITY: u8 = 92;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CompressionPreset {
    Original,
    Light,
    Balanced,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ResolvedPageProfile {
    pub preset: CompressionPreset,
    /// The quality the request asks for; `None` leaves it automatic.
    pub jpeg_quality: Option<u8>,
    /// The resolution the preset scales images down to; `None` leaves them at their own.
    pub target_dpi: Option<u16>,
}

/// What a request for page images asks for, decided here for every workflow.
///
/// The preset decides the resolution. A quality asked with it decides the compression; without
/// one the quality is automatic, which lets an image that needs no change stay as it is.
/// `Original` asks for neither.
pub(crate) fn resolve_page_profile(
    preset: CompressionPreset,
    jpeg_quality: Option<u8>,
) -> ResolvedPageProfile {
    let jpeg_quality = jpeg_quality.map(|quality| quality.clamp(1, 100));
    let (jpeg_quality, target_dpi) = match preset {
        CompressionPreset::Original => (None, None),
        CompressionPreset::Light => (jpeg_quality, Some(220)),
        CompressionPreset::Balanced => (jpeg_quality, Some(170)),
        CompressionPreset::Compact => (jpeg_quality, Some(120)),
    };

    ResolvedPageProfile {
        preset,
        jpeg_quality,
        target_dpi,
    }
}

#[cfg(test)]
mod tests {
    use super::{CompressionPreset, resolve_page_profile};

    #[test]
    fn a_preset_decides_the_resolution_and_a_quality_asked_with_it_wins() {
        for (preset, target_dpi) in [
            (CompressionPreset::Light, 220),
            (CompressionPreset::Balanced, 170),
            (CompressionPreset::Compact, 120),
        ] {
            let profile = resolve_page_profile(preset, Some(70));
            assert_eq!(profile.preset, preset);
            assert_eq!(profile.target_dpi, Some(target_dpi));
            assert_eq!(profile.jpeg_quality, Some(70));
        }
    }

    #[test]
    fn a_preset_without_a_quality_leaves_the_quality_automatic() {
        for preset in [
            CompressionPreset::Light,
            CompressionPreset::Balanced,
            CompressionPreset::Compact,
        ] {
            assert_eq!(resolve_page_profile(preset, None).jpeg_quality, None);
        }
    }

    #[test]
    fn a_quality_asked_with_a_preset_stays_within_the_jpeg_range() {
        let preset = CompressionPreset::Light;
        assert_eq!(resolve_page_profile(preset, Some(0)).jpeg_quality, Some(1));
        assert_eq!(
            resolve_page_profile(preset, Some(255)).jpeg_quality,
            Some(100)
        );
    }

    #[test]
    fn original_disables_automatic_reencoding() {
        let profile = resolve_page_profile(CompressionPreset::Original, Some(70));
        assert_eq!(profile.jpeg_quality, None);
        assert_eq!(profile.target_dpi, None);
    }
}
