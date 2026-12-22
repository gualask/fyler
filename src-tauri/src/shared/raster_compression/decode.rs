use anyhow::{Context, Result};
use image::metadata::Orientation;
use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::{JpegDecoder, JpegScale};

use super::source::{MAX_IMAGE_DIMENSION, exif_orientation, validate_image_dimensions};
use super::{ColorProfile, Raster, RasterColor};

/// The sizes a JPEG is reduced to while it is decoded, smallest first.
const NATIVE_SCALES: [JpegScale; 3] = [JpegScale::Eighth, JpegScale::Quarter, JpegScale::Half];

/// A JPEG whose headers are read and whose size is within the supported limits.
pub(crate) struct JpegSource<'a> {
    decoder: JpegDecoder<ZCursor<&'a [u8]>>,
    width: u32,
    height: u32,
    color: RasterColor,
}

impl<'a> JpegSource<'a> {
    /// Reads a source to show: damaged picture data decodes to what is left of it.
    pub(crate) fn read(bytes: &'a [u8]) -> Result<Self> {
        Self::read_with(bytes, false)
    }

    /// Reads a source to rewrite: damaged picture data fails, so the original can be kept.
    fn read_intact(bytes: &'a [u8]) -> Result<Self> {
        Self::read_with(bytes, true)
    }

    fn read_with(bytes: &'a [u8], strict: bool) -> Result<Self> {
        let options = DecoderOptions::default()
            .set_strict_mode(strict)
            .set_max_width(MAX_IMAGE_DIMENSION as usize)
            .set_max_height(MAX_IMAGE_DIMENSION as usize);
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
        decoder
            .decode_headers()
            .context("failed to read jpeg headers")?;
        let info = decoder.info().context("jpeg headers missing")?;
        let (width, height) = (u32::from(info.width), u32::from(info.height));
        validate_image_dimensions(width, height)?;
        let color = match info.components {
            1 => RasterColor::Gray,
            3 => RasterColor::Rgb,
            4 => RasterColor::Cmyk,
            components => anyhow::bail!("unsupported jpeg component count: {components}"),
        };
        Ok(Self {
            decoder,
            width,
            height,
            color,
        })
    }

    pub(crate) fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The color the source is stored in, whichever transform its samples went through.
    pub(crate) fn color(&self) -> RasterColor {
        self.color
    }

    /// Whether the colors are stored as brightness and color differences, which the decoder turns
    /// back. A gray source has none to turn.
    pub(crate) fn stores_color_differences(&self) -> Option<bool> {
        match self.decoder.input_colorspace()? {
            ColorSpace::YCbCr | ColorSpace::YCCK => Some(true),
            ColorSpace::RGB | ColorSpace::CMYK => Some(false),
            _ => None,
        }
    }

    /// The profile of the samples as they are stored.
    pub(crate) fn color_profile(&self) -> Option<ColorProfile> {
        ColorProfile::read(self.decoder.icc_profile()?, self.color)
    }

    pub(super) fn orientation(&self) -> Orientation {
        exif_orientation(self.decoder.exif().map(Vec::as_slice))
    }

    /// Whether the picture must be turned to look as its metadata asks.
    pub(crate) fn is_turned(&self) -> bool {
        self.orientation() != Orientation::NoTransforms
    }

    /// Whether any JPEG reader can decode the source: eight bits per sample, coded with a DCT.
    pub(crate) fn is_widely_readable(&self) -> bool {
        self.decoder
            .info()
            .is_some_and(|info| info.pixel_density == 8 && !info.sof.is_lossless())
    }

    /// The smallest native size that is not below `target` on either side.
    ///
    /// None fits when the target is over half the source, or when the source has no native sizes
    /// because it is coded without a DCT: it is then decoded at full size.
    fn scale_covering(&self, target: (u32, u32)) -> Option<JpegScale> {
        NATIVE_SCALES.into_iter().find(|scale| {
            self.decoder
                .scaled_dimensions(*scale)
                .is_some_and(|(width, height)| {
                    width >= target.0 as usize && height >= target.1 as usize
                })
        })
    }

    /// The size of the picture held in memory while a decode for `target` runs.
    ///
    /// A progressive source is held whole until its last scan, however small it comes out.
    pub(super) fn dimensions_in_memory(&self, target: Option<(u32, u32)>) -> (u32, u32) {
        let progressive = self
            .decoder
            .info()
            .is_some_and(|info| info.sof.is_progressive());
        target
            .filter(|_| !progressive)
            .and_then(|target| self.scale_covering(target))
            .and_then(|scale| self.decoder.scaled_dimensions(scale))
            .and_then(|(width, height)| {
                Some((u32::try_from(width).ok()?, u32::try_from(height).ok()?))
            })
            .unwrap_or_else(|| self.dimensions())
    }

    /// Decodes into `color`, no smaller than `target` and usually larger: callers resize the rest.
    ///
    /// RGB can be asked of every source; the other colors only of a source stored in them. CMYK
    /// comes out as the file stores it, which for a JPEG file is inverted.
    pub(crate) fn decode(
        mut self,
        color: RasterColor,
        target: Option<(u32, u32)>,
    ) -> Result<Raster> {
        let scale = target.and_then(|target| self.scale_covering(target));
        let options = self
            .decoder
            .options()
            .jpeg_set_out_colorspace(color_space(color))
            .jpeg_set_scale(scale);
        self.decoder.set_options(options);
        let (width, height) = self
            .decoder
            .output_dimensions()
            .context("jpeg dimensions missing")?;
        let data = self
            .decoder
            .decode()
            .context("failed to decode jpeg image")?;
        Ok(Raster::new(
            u32::try_from(width)?,
            u32::try_from(height)?,
            color,
            data,
        ))
    }
}

fn color_space(color: RasterColor) -> ColorSpace {
    match color {
        RasterColor::Gray => ColorSpace::Luma,
        RasterColor::GrayAlpha => ColorSpace::LumaA,
        RasterColor::Rgb => ColorSpace::RGB,
        RasterColor::Rgba => ColorSpace::RGBA,
        RasterColor::Cmyk => ColorSpace::CMYK,
    }
}

/// Decodes JPEG bytes that are about to be rewritten, in the color they are stored in.
///
/// Fails on damaged data and on a color other than the expected one.
pub(crate) fn decode_jpeg(
    bytes: &[u8],
    expected_color: RasterColor,
    resize_to: Option<(u32, u32)>,
) -> Result<Raster> {
    let source = JpegSource::read_intact(bytes)?;
    let color = source.color();
    anyhow::ensure!(
        color == expected_color,
        "jpeg decode color space mismatch: expected {expected_color:?}, got {color:?}"
    );
    source.decode(color, resize_to)
}

#[cfg(test)]
mod tests {
    use super::{JpegSource, decode_jpeg};
    use crate::shared::raster_compression::{JpegColor, RasterColor, encode_jpeg};

    fn flat_jpeg(pixel: &[u8], width: u32, height: u32, color: JpegColor) -> Vec<u8> {
        let pixels = pixel.repeat((width * height) as usize);
        encode_jpeg(&pixels, width, height, color, 95).expect("encode flat jpeg")
    }

    /// Replaces the marker that says how the picture is coded.
    fn with_frame_marker(mut jpeg: Vec<u8>, marker: u8) -> Vec<u8> {
        let frame = jpeg
            .windows(2)
            .position(|bytes| bytes == [0xff, 0xc0])
            .expect("baseline frame marker");
        jpeg[frame + 1] = marker;
        jpeg
    }

    #[test]
    fn every_stored_color_keeps_its_values_at_full_and_reduced_size() -> anyhow::Result<()> {
        let sources = [
            (vec![70], JpegColor::Luma, RasterColor::Gray, vec![70]),
            (
                vec![200, 90, 30],
                JpegColor::Rgb,
                RasterColor::Rgb,
                vec![200, 90, 30],
            ),
            (
                vec![20, 180, 230, 40],
                JpegColor::Cmyk,
                RasterColor::Cmyk,
                vec![235, 75, 25, 215],
            ),
        ];
        for (pixel, encoded_as, stored_as, stored) in sources {
            let jpeg = flat_jpeg(&pixel, 64, 48, encoded_as);
            for (target, dimensions) in [(None, (64, 48)), (Some((16, 12)), (16, 12))] {
                let raster = decode_jpeg(&jpeg, stored_as, target)?;

                assert_eq!((raster.width(), raster.height()), dimensions);
                assert_eq!(raster.color(), stored_as);
                assert_eq!(
                    raster.data().len(),
                    (dimensions.0 * dimensions.1) as usize * stored.len()
                );
                for (index, value) in raster.data().iter().enumerate() {
                    let expected = stored[index % stored.len()];
                    assert!(
                        value.abs_diff(expected) <= 4,
                        "{stored_as:?} at {dimensions:?}: got {value}, expected {expected}"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_reduced_decode_covers_the_target_on_both_sides() -> anyhow::Result<()> {
        let jpeg = flat_jpeg(&[128, 128, 128], 800, 400, JpegColor::Rgb);
        let cases = [
            ((90, 45), (100, 50)),
            ((100, 50), (100, 50)),
            ((101, 50), (200, 100)),
            ((90, 60), (200, 100)),
            ((400, 200), (400, 200)),
            ((401, 200), (800, 400)),
        ];
        for (target, decoded) in cases {
            let raster = decode_jpeg(&jpeg, RasterColor::Rgb, Some(target))?;
            assert_eq!(
                (raster.width(), raster.height()),
                decoded,
                "target {target:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_progressive_source_takes_its_whole_size_in_memory() -> anyhow::Result<()> {
        let pixels = vec![128; 800 * 400 * 3];
        let mut progressive = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut progressive, 90);
        encoder.set_progressive(true);
        encoder.encode(&pixels, 800, 400, jpeg_encoder::ColorType::Rgb)?;
        let sequential = encode_jpeg(&pixels, 800, 400, JpegColor::Rgb, 90)?;

        for (jpeg, reduced) in [(sequential, (100, 50)), (progressive, (800, 400))] {
            let source = JpegSource::read(&jpeg)?;

            assert_eq!(source.dimensions_in_memory(None), (800, 400));
            assert_eq!(source.dimensions_in_memory(Some((90, 45))), reduced);
        }
        Ok(())
    }

    #[test]
    fn a_color_other_than_the_expected_one_is_refused() {
        let jpeg = flat_jpeg(&[0, 255, 255, 0], 16, 16, JpegColor::Cmyk);

        assert!(decode_jpeg(&jpeg, RasterColor::Rgb, None).is_err());
    }

    #[test]
    fn a_truncated_source_can_be_shown_but_not_rewritten() -> anyhow::Result<()> {
        let pixels: Vec<u8> = (0..64 * 64 * 3).map(|index| (index * 37) as u8).collect();
        let mut jpeg = encode_jpeg(&pixels, 64, 64, JpegColor::Rgb, 90)?;
        jpeg.truncate(jpeg.len() / 2);

        assert!(decode_jpeg(&jpeg, RasterColor::Rgb, None).is_err());
        let shown = JpegSource::read(&jpeg)?.decode(RasterColor::Rgb, None)?;
        assert_eq!((shown.width(), shown.height()), (64, 64));
        Ok(())
    }

    #[test]
    fn only_dct_and_huffman_coding_counts_as_widely_readable() -> anyhow::Result<()> {
        const LOSSLESS: u8 = 0xc3;
        const ARITHMETIC: u8 = 0xc9;
        let jpeg = flat_jpeg(&[90, 90, 90], 16, 16, JpegColor::Rgb);

        assert!(JpegSource::read(&jpeg)?.is_widely_readable());
        for marker in [LOSSLESS, ARITHMETIC] {
            let jpeg = with_frame_marker(jpeg.clone(), marker);
            assert!(!JpegSource::read(&jpeg).is_ok_and(|source| source.is_widely_readable()));
        }
        Ok(())
    }
}
