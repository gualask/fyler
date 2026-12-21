use std::io::Cursor;
use std::sync::Arc;

use anyhow::{Context, Result};
use image::{ImageDecoder, codecs::png::PngDecoder};
use moxcms::{
    ColorProfile as IccProfile, DataColorSpace, Layout, Transform8BitExecutor, TransformOptions,
};

use super::RasterColor;

/// The ICC profile of a picture: what its samples look like. Without one they are read as sRGB.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ColorProfile {
    icc: Arc<[u8]>,
}

impl ColorProfile {
    /// Takes a profile that describes samples in `color`, or nothing when it is damaged or
    /// describes others.
    pub(super) fn read(icc: Vec<u8>, color: RasterColor) -> Option<Self> {
        let described = match IccProfile::new_from_slice(&icc).ok()?.color_space {
            DataColorSpace::Gray => color == RasterColor::Gray,
            DataColorSpace::Rgb => matches!(color, RasterColor::Rgb | RasterColor::Rgba),
            DataColorSpace::Cmyk => color == RasterColor::Cmyk,
            _ => false,
        };
        described.then(|| Self { icc: icc.into() })
    }

    /// Reads the profile of a PNG file whose samples are in `color`.
    pub(crate) fn of_png(png: &[u8], color: RasterColor) -> Option<Self> {
        let mut decoder = PngDecoder::new(Cursor::new(png)).ok()?;
        Self::read(decoder.icc_profile().ok()??, color)
    }

    pub(crate) fn icc(&self) -> &[u8] {
        &self.icc
    }

    /// Prepares the conversion of samples from this profile to sRGB, when the profile allows one.
    pub(crate) fn to_srgb(&self, samples: ProfiledSamples) -> Option<SrgbConversion> {
        let (from, to) = samples.layouts();
        let executor = IccProfile::new_from_slice(&self.icc)
            .ok()?
            .create_transform_8bit(
                from,
                &IccProfile::new_srgb(),
                to,
                TransformOptions::default(),
            )
            .ok()?;
        Some(SrgbConversion { executor, from, to })
    }
}

/// The samples a conversion to sRGB takes. They come out as RGB, with their alpha if they have it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ProfiledSamples {
    Gray,
    GrayAlpha,
    Rgb,
    /// Ink amounts, not inverted.
    Cmyk,
}

impl ProfiledSamples {
    fn layouts(self) -> (Layout, Layout) {
        match self {
            Self::Gray => (Layout::Gray, Layout::Rgb),
            Self::GrayAlpha => (Layout::GrayAlpha, Layout::Rgba),
            Self::Rgb => (Layout::Rgb, Layout::Rgb),
            // The name the library has for any four channels.
            Self::Cmyk => (Layout::Rgba, Layout::Rgb),
        }
    }
}

pub(crate) struct SrgbConversion {
    executor: Arc<Transform8BitExecutor>,
    from: Layout,
    to: Layout,
}

impl SrgbConversion {
    pub(crate) fn apply(&self, samples: &[u8]) -> Result<Vec<u8>> {
        let mut converted = vec![0; samples.len() / self.from.channels() * self.to.channels()];
        self.executor
            .transform(samples, &mut converted)
            .context("failed to convert colors to sRGB")?;
        Ok(converted)
    }
}

#[cfg(test)]
impl ColorProfile {
    /// A profile whose red is stronger than the one of sRGB, as phone cameras use.
    pub(crate) fn display_p3() -> Self {
        Self {
            icc: IccProfile::new_display_p3()
                .encode()
                .expect("encode profile")
                .into(),
        }
    }

    /// Inks that print nothing but black: only the last one makes the paper darker.
    pub(crate) fn black_ink_only() -> Self {
        const MIDDLE: u16 = 0x8000;
        let straight_lines = |channels| moxcms::LutStore::Store16([0, u16::MAX].repeat(channels));
        // Both ends of each ink, the last ink first to change, as lightness and two color axes.
        let printed = (0..16)
            .flat_map(|inks| [if inks % 2 == 0 { 0xff00 } else { 0 }, MIDDLE, MIDDLE])
            .collect();
        let mut profile = IccProfile::new_gray_with_gamma(1.0);
        profile.gray_trc = None;
        profile.color_space = DataColorSpace::Cmyk;
        profile.pcs = DataColorSpace::Lab;
        profile.profile_class = moxcms::ProfileClass::OutputDevice;
        profile.lut_a_to_b_perceptual = Some(moxcms::LutWarehouse::Lut(moxcms::LutDataType {
            num_input_channels: 4,
            num_output_channels: 3,
            num_clut_grid_points: 2,
            matrix: moxcms::Matrix3d::IDENTITY,
            num_input_table_entries: 2,
            num_output_table_entries: 2,
            input_table: straight_lines(4),
            clut_table: moxcms::LutStore::Store16(printed),
            output_table: straight_lines(3),
            lut_type: moxcms::LutType::Lut16,
        }));
        Self {
            icc: profile.encode().expect("encode profile").into(),
        }
    }

    /// A gray whose middle values are darker than those of sRGB.
    pub(crate) fn dark_gray() -> Self {
        Self {
            icc: IccProfile::new_gray_with_gamma(3.0)
                .encode()
                .expect("encode profile")
                .into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ColorProfile, ProfiledSamples};
    use crate::shared::raster_compression::RasterColor;

    #[test]
    fn a_profile_is_taken_only_for_the_samples_it_describes() {
        let rgb = ColorProfile::display_p3();
        let gray = ColorProfile::dark_gray();
        for (profile, color, taken) in [
            (&rgb, RasterColor::Rgb, true),
            (&rgb, RasterColor::Rgba, true),
            (&rgb, RasterColor::Gray, false),
            (&rgb, RasterColor::Cmyk, false),
            (&gray, RasterColor::Gray, true),
            (&gray, RasterColor::Rgb, false),
        ] {
            let read = ColorProfile::read(profile.icc().to_vec(), color);
            assert_eq!(read.is_some(), taken, "{color:?}");
        }
        assert_eq!(
            ColorProfile::read(b"not a profile".to_vec(), RasterColor::Rgb),
            None
        );
    }

    #[test]
    fn samples_converted_to_srgb_keep_their_look() -> anyhow::Result<()> {
        let to_srgb = |profile: ColorProfile, samples| {
            profile.to_srgb(samples).expect("a profile to convert from")
        };
        let rgb = to_srgb(ColorProfile::display_p3(), ProfiledSamples::Rgb);
        // The same red takes a higher value where the strongest red is weaker; grays do not move.
        let converted = rgb.apply(&[200, 60, 30, 128, 128, 128])?;
        assert!(converted[0] >= 210, "{converted:?}");
        assert!(converted[3..].iter().all(|gray| gray.abs_diff(128) <= 1));

        let gray = to_srgb(ColorProfile::dark_gray(), ProfiledSamples::GrayAlpha);
        let converted = gray.apply(&[128, 77, 255, 255])?;
        assert!(converted[0] < 110 && converted[0] == converted[1]);
        assert_eq!(converted[3..], [77, 255, 255, 255, 255]);
        Ok(())
    }
}
