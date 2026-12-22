use std::sync::Arc;

use anyhow::{Context, Result};
use image::DynamicImage;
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
            DataColorSpace::Gray => matches!(color, RasterColor::Gray | RasterColor::GrayAlpha),
            DataColorSpace::Rgb => matches!(color, RasterColor::Rgb | RasterColor::Rgba),
            DataColorSpace::Cmyk => color == RasterColor::Cmyk,
            _ => false,
        };
        described.then(|| Self { icc: icc.into() })
    }

    pub(crate) fn icc(&self) -> &[u8] {
        &self.icc
    }

    /// Prepares the conversion of samples from this profile to sRGB, when the profile allows one.
    pub(crate) fn to_srgb(&self, samples: ProfiledSamples) -> Option<SrgbConversion> {
        let from = samples.layout();
        let executor = IccProfile::new_from_slice(&self.icc)
            .ok()?
            .create_transform_8bit(
                from,
                &IccProfile::new_srgb(),
                Layout::Rgb,
                TransformOptions::default(),
            )
            .ok()?;
        Some(SrgbConversion { executor, from })
    }

    /// Gives gray pixels in sRGB the look this profile describes. They stay gray: only a table of
    /// colors could tint them, and no conversion takes the table of a gray.
    pub(super) fn gray_as_srgb(&self, image: DynamicImage) -> Result<DynamicImage> {
        let Some(conversion) = self.to_srgb(ProfiledSamples::Gray) else {
            return Ok(image);
        };
        let every_gray: Vec<u8> = (0..=u8::MAX).collect();
        let looks = conversion.apply(&every_gray)?;
        let look = |gray: u8| looks[usize::from(gray) * Layout::Rgb.channels()];

        Ok(if image.color().has_alpha() {
            let mut gray = image.into_luma_alpha8();
            gray.pixels_mut()
                .for_each(|pixel| pixel.0[0] = look(pixel.0[0]));
            gray.into()
        } else {
            let mut gray = image.into_luma8();
            gray.pixels_mut()
                .for_each(|pixel| pixel.0[0] = look(pixel.0[0]));
            gray.into()
        })
    }

    /// Gives the RGB samples that show an sRGB color in this profile, when the profile allows it.
    pub(crate) fn express_srgb(&self, color: [u8; 3]) -> Option<[u8; 3]> {
        let mut expressed = [0; 3];
        IccProfile::new_srgb()
            .create_transform_8bit(
                Layout::Rgb,
                &IccProfile::new_from_slice(&self.icc).ok()?,
                Layout::Rgb,
                TransformOptions::default(),
            )
            .ok()?
            .transform(&color, &mut expressed)
            .ok()?;
        Some(expressed)
    }
}

/// The samples a conversion to sRGB takes. They come out as RGB.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ProfiledSamples {
    Gray,
    Rgb,
    /// Ink amounts, not inverted.
    Cmyk,
}

impl ProfiledSamples {
    fn layout(self) -> Layout {
        match self {
            Self::Gray => Layout::Gray,
            Self::Rgb => Layout::Rgb,
            // The name the library has for any four channels.
            Self::Cmyk => Layout::Rgba,
        }
    }
}

pub(crate) struct SrgbConversion {
    executor: Arc<Transform8BitExecutor>,
    from: Layout,
}

impl SrgbConversion {
    pub(crate) fn apply(&self, samples: &[u8]) -> Result<Vec<u8>> {
        let mut converted = vec![0; samples.len() / self.from.channels() * Layout::Rgb.channels()];
        self.executor
            .transform(samples, &mut converted)
            .context("failed to convert colors to sRGB")?;
        Ok(converted)
    }
}

/// The middle of a color axis, where there is no color.
#[cfg(test)]
const NEUTRAL: u16 = 0x8000;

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
        // Both ends of each ink, the last ink first to change.
        let printed = (0..16)
            .flat_map(|inks| [if inks % 2 == 0 { 0xff00 } else { 0 }, NEUTRAL, NEUTRAL])
            .collect();
        Self::from_table(DataColorSpace::Cmyk, 4, printed)
    }

    /// A gray printed with a warm ink, like an old photograph: only its white has no color.
    pub(crate) fn warm_gray() -> Self {
        let printed = vec![
            0x4000,
            NEUTRAL + 0x1000,
            NEUTRAL + 0x2000,
            0xff00,
            NEUTRAL,
            NEUTRAL,
        ];
        Self::from_table(DataColorSpace::Gray, 1, printed)
    }

    /// Describes both ends of each channel by lightness and two color axes.
    fn from_table(color_space: DataColorSpace, channels: u8, looks: Vec<u16>) -> Self {
        let straight_lines = |channels| moxcms::LutStore::Store16([0, u16::MAX].repeat(channels));
        let mut profile = IccProfile::new_gray_with_gamma(1.0);
        profile.gray_trc = None;
        profile.color_space = color_space;
        profile.pcs = DataColorSpace::Lab;
        profile.profile_class = moxcms::ProfileClass::OutputDevice;
        profile.lut_a_to_b_perceptual = Some(moxcms::LutWarehouse::Lut(moxcms::LutDataType {
            num_input_channels: channels,
            num_output_channels: 3,
            num_clut_grid_points: 2,
            matrix: moxcms::Matrix3d::IDENTITY,
            num_input_table_entries: 2,
            num_output_table_entries: 2,
            input_table: straight_lines(usize::from(channels)),
            clut_table: moxcms::LutStore::Store16(looks),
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
    use image::{DynamicImage, GrayAlphaImage, GrayImage};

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
    fn an_srgb_color_expressed_in_a_profile_keeps_its_look() -> anyhow::Result<()> {
        let profile = ColorProfile::display_p3();
        let to_srgb = profile
            .to_srgb(ProfiledSamples::Rgb)
            .expect("a profile to convert from");
        for color in [[200, 60, 30], [255, 255, 255], [0, 0, 0], [90, 90, 90]] {
            let expressed = profile
                .express_srgb(color)
                .expect("a profile to convert to");

            let shown = to_srgb.apply(&expressed)?;
            assert!(
                (0..3).all(|channel| shown[channel].abs_diff(color[channel]) <= 2),
                "{color:?} is shown as {shown:?}"
            );
        }
        Ok(())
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

        let gray = to_srgb(ColorProfile::dark_gray(), ProfiledSamples::Gray);
        let converted = gray.apply(&[128, 255])?;
        assert!(converted[0] < 110 && converted[0] == converted[1]);
        assert_eq!(converted[3..], [255; 3]);
        Ok(())
    }

    #[test]
    fn gray_pixels_take_the_look_of_their_profile_and_stay_gray() -> anyhow::Result<()> {
        let profile = ColorProfile::dark_gray();
        let expected = profile
            .to_srgb(ProfiledSamples::Gray)
            .expect("a profile to convert from")
            .apply(&[128])?[0];

        let gray = GrayImage::from_pixel(2, 2, image::Luma([128]));
        let shown = profile.gray_as_srgb(gray.into())?;
        let faded = GrayAlphaImage::from_pixel(2, 2, image::LumaA([128, 77]));
        let shown_faded = profile.gray_as_srgb(faded.into())?;

        let look = GrayImage::from_pixel(2, 2, image::Luma([expected]));
        let faded_look = GrayAlphaImage::from_pixel(2, 2, image::LumaA([expected, 77]));
        assert_eq!(shown, DynamicImage::from(look));
        assert_eq!(shown_faded, DynamicImage::from(faded_look));
        Ok(())
    }

    /// `gray_as_srgb` keeps one channel: it would lose the tint of a profile that converts.
    #[test]
    fn a_gray_profile_that_tints_does_not_convert() {
        let warm = ColorProfile::warm_gray();

        assert!(ColorProfile::read(warm.icc().to_vec(), RasterColor::Gray).is_some());
        assert!(warm.to_srgb(ProfiledSamples::Gray).is_none());
    }
}
