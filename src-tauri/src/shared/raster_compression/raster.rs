use anyhow::Result;
use image::{DynamicImage, RgbImage};

use super::resize::resize_interleaved;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RasterColor {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
    Cmyk,
}

impl RasterColor {
    /// How many samples each pixel has.
    pub(crate) fn components(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba | Self::Cmyk => 4,
        }
    }

    /// How many bytes the samples of a raster take.
    pub(crate) fn byte_size(self, width: u32, height: u32) -> u64 {
        (u64::from(width) * u64::from(height)).saturating_mul(self.components() as u64)
    }
}

/// Workflow-neutral interleaved eight-bit raster pixels.
#[derive(Debug)]
pub(crate) struct Raster {
    width: u32,
    height: u32,
    color: RasterColor,
    data: Vec<u8>,
}

impl Raster {
    pub(crate) fn new(width: u32, height: u32, color: RasterColor, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            color,
            data,
        }
    }

    pub(crate) fn from_rgb_image(image: RgbImage) -> Self {
        let (width, height) = image.dimensions();
        Self::new(width, height, RasterColor::Rgb, image.into_raw())
    }

    /// Takes the pixels of an image with no more channels than it has: as RGB, a gray one would
    /// repeat every sample three times.
    pub(crate) fn from_image(image: DynamicImage) -> Self {
        let (width, height) = (image.width(), image.height());
        let (color, data) = match (image.color().has_color(), image.color().has_alpha()) {
            (false, false) => (RasterColor::Gray, image.into_luma8().into_raw()),
            (false, true) => (RasterColor::GrayAlpha, image.into_luma_alpha8().into_raw()),
            (true, false) => (RasterColor::Rgb, image.into_rgb8().into_raw()),
            (true, true) => (RasterColor::Rgba, image.into_rgba8().into_raw()),
        };
        Self::new(width, height, color, data)
    }

    /// Reduces the raster. A larger size is refused: it would add bytes without adding detail.
    pub(crate) fn resize(self, dimensions: Option<(u32, u32)>) -> Result<Self> {
        let Some((width, height)) = dimensions else {
            return Ok(self);
        };
        anyhow::ensure!(
            width <= self.width && height <= self.height,
            "raster upscaling is not supported"
        );
        self.scale((width, height))
    }

    /// Brings the raster to a size, larger or smaller, to draw it into another picture.
    pub(crate) fn scale(self, (width, height): (u32, u32)) -> Result<Self> {
        if (width, height) == (self.width, self.height) {
            return Ok(self);
        }

        let data = resize_interleaved(
            self.data,
            (self.width, self.height),
            (width, height),
            self.color,
        )?;
        Ok(Self::new(width, height, self.color, data))
    }

    /// Replaces every sample with its complement.
    pub(crate) fn invert(&mut self) {
        for sample in &mut self.data {
            *sample = 255 - *sample;
        }
    }

    pub(crate) fn width(&self) -> u32 {
        self.width
    }

    pub(crate) fn height(&self) -> u32 {
        self.height
    }

    pub(crate) fn color(&self) -> RasterColor {
        self.color
    }

    pub(crate) fn data(&self) -> &[u8] {
        &self.data
    }

    pub(crate) fn into_data(self) -> Vec<u8> {
        self.data
    }
}

#[cfg(test)]
mod tests {
    use image::{DynamicImage, GrayAlphaImage, GrayImage, RgbImage, RgbaImage};

    use super::{Raster, RasterColor};

    #[test]
    fn an_image_gives_no_more_channels_than_it_has() {
        for (image, color) in [
            (DynamicImage::from(GrayImage::new(3, 2)), RasterColor::Gray),
            (DynamicImage::new_luma16(3, 2), RasterColor::Gray),
            (GrayAlphaImage::new(3, 2).into(), RasterColor::GrayAlpha),
            (RgbImage::new(3, 2).into(), RasterColor::Rgb),
            (RgbaImage::new(3, 2).into(), RasterColor::Rgba),
        ] {
            let raster = Raster::from_image(image);

            assert_eq!(raster.color(), color);
            assert_eq!(raster.data().len() as u64, color.byte_size(3, 2));
        }
    }

    #[test]
    fn a_size_too_large_to_count_is_the_largest_one() {
        assert_eq!(RasterColor::Rgba.byte_size(u32::MAX, u32::MAX), u64::MAX);
    }

    #[test]
    fn resize_preserves_color_and_uses_target_dimensions() -> anyhow::Result<()> {
        let raster = Raster::new(4, 4, RasterColor::Rgb, vec![64; 4 * 4 * 3]);

        let resized = raster.resize(Some((2, 3)))?;

        assert_eq!((resized.width(), resized.height()), (2, 3));
        assert_eq!(resized.color(), RasterColor::Rgb);
        assert_eq!(resized.data().len(), 2 * 3 * 3);
        Ok(())
    }

    #[test]
    fn resize_rejects_enlargement() {
        let raster = Raster::new(4, 4, RasterColor::Rgb, vec![64; 4 * 4 * 3]);

        assert!(raster.resize(Some((5, 4))).is_err());
    }

    #[test]
    fn scale_goes_both_ways() -> anyhow::Result<()> {
        for dimensions in [(2, 3), (4, 4), (9, 7)] {
            let raster = Raster::new(4, 4, RasterColor::Rgb, vec![64; 4 * 4 * 3]);

            let scaled = raster.scale(dimensions)?;

            assert_eq!((scaled.width(), scaled.height()), dimensions);
            assert!(scaled.data().iter().all(|&sample| sample == 64));
        }
        Ok(())
    }
}
