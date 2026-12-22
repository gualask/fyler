use std::io::Write;

use anyhow::{Context, Result};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, metadata::Orientation};

use super::source::exif_orientation;
use super::{Raster, RasterColor};

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Higher levels take several times as long to save a few percent.
const DEFLATE_LEVEL: u8 = 3;

/// The pixels of a PNG as its file stores them: opaque eight-bit rows, each after the byte that
/// names its filter, deflated together.
pub(crate) struct PngRows {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) color: RasterColor,
    pub(crate) deflated: Vec<u8>,
}

impl PngRows {
    /// Takes the rows out of a PNG file, or nothing when it holds another kind of pixels or its
    /// metadata turns them.
    ///
    /// The rows are not decoded: whoever takes them from a source has to check that they can be.
    pub(crate) fn read(png: &[u8]) -> Option<Self> {
        let (kind, header, mut rest) = split_chunk(png.strip_prefix(SIGNATURE)?)?;
        if kind != b"IHDR" {
            return None;
        }
        let (width, header) = header.split_first_chunk::<4>()?;
        let (height, format) = header.split_first_chunk::<4>()?;
        // Bit depth, color type, compression, filter method, interlacing.
        let color = match format {
            [8, 0, 0, 0, 0] => RasterColor::Gray,
            [8, 2, 0, 0, 0] => RasterColor::Rgb,
            _ => return None,
        };

        let mut deflated = Vec::with_capacity(rest.len());
        loop {
            let (kind, data, next) = split_chunk(rest)?;
            match kind {
                b"IDAT" => deflated.extend_from_slice(data),
                b"tRNS" => return None,
                b"eXIf" if exif_orientation(Some(data)) != Orientation::NoTransforms => {
                    return None;
                }
                b"IEND" => break,
                _ => {}
            }
            rest = next;
        }
        (!deflated.is_empty()).then_some(Self {
            width: u32::from_be_bytes(*width),
            height: u32::from_be_bytes(*height),
            color,
            deflated,
        })
    }

    /// Whether the file hardly compressed its rows, as programs that save in a hurry do.
    ///
    /// The rows of a photograph take about half of its raw size.
    pub(crate) fn are_loosely_packed(&self) -> bool {
        self.deflated.len() as u64 > self.color.byte_size(self.width, self.height) / 10 * 9
    }

    /// Encodes a gray or RGB raster with a filter chosen for each row, or gives nothing when the
    /// samples are smaller without filters.
    ///
    /// Filters shrink photographs and gradients but enlarge flat graphics.
    pub(crate) fn encode_if_smaller(raster: &Raster) -> Result<Option<Self>> {
        // A thread of its own rather than a Rayon task: a worker waiting for one could start
        // another image, which would wait for the decode budget held here.
        let (filtered, unfiltered) = std::thread::scope(|scope| {
            let unfiltered = scope.spawn(|| {
                let mut size = ByteCount(0);
                encode_png(raster, FilterType::NoFilter, &mut size).map(|()| size.0)
            });
            let mut png = Vec::new();
            let filtered = encode_png(raster, FilterType::Adaptive, &mut png).map(|()| png);
            (filtered, unfiltered.join())
        });
        let filtered = filtered?;
        let unfiltered = unfiltered.map_err(|_| anyhow::anyhow!("PNG row encoding panicked"))??;
        if filtered.len() >= unfiltered {
            return Ok(None);
        }
        Self::read(&filtered)
            .context("the encoded PNG holds no rows")
            .map(Some)
    }
}

fn encode_png(raster: &Raster, filter: FilterType, output: impl Write) -> Result<()> {
    let color = match raster.color() {
        RasterColor::Gray => ExtendedColorType::L8,
        RasterColor::Rgb => ExtendedColorType::Rgb8,
        color => anyhow::bail!("{color:?} pixels cannot become opaque PNG rows"),
    };
    PngEncoder::new_with_quality(output, CompressionType::Level(DEFLATE_LEVEL), filter)
        .write_image(raster.data(), raster.width(), raster.height(), color)
        .context("failed to encode PNG rows")
}

/// Counts the bytes written to it instead of keeping them.
struct ByteCount(usize);

impl Write for ByteCount {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Splits a chunk from what follows it: its kind and its data, without the checksum.
fn split_chunk(bytes: &[u8]) -> Option<(&[u8; 4], &[u8], &[u8])> {
    let (length, bytes) = bytes.split_first_chunk::<4>()?;
    let (kind, bytes) = bytes.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
    let (data, bytes) = bytes.split_at_checked(length)?;
    let (_checksum, rest) = bytes.split_first_chunk::<4>()?;
    Some((kind, data, rest))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{DynamicImage, GrayImage, ImageFormat, RgbImage, RgbaImage};

    use super::PngRows;
    use crate::shared::raster_compression::{Raster, RasterColor};

    fn png(image: DynamicImage) -> anyhow::Result<Vec<u8>> {
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageFormat::Png)?;
        Ok(bytes.into_inner())
    }

    /// Adds a chunk after the header, without the checksum nobody reads here.
    fn with_chunk(png: &[u8], kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let (header, rest) = png.split_at(33);
        let length = u32::try_from(data.len()).expect("a small chunk");
        [header, &length.to_be_bytes(), kind, data, &[0; 4], rest].concat()
    }

    fn exif(orientation: u8) -> Vec<u8> {
        let entry = [0x12, 1, 3, 0, 1, 0, 0, 0, orientation, 0, 0, 0];
        [b"II*\0\x08\0\0\0\x01\0".as_slice(), &entry, &[0; 4]].concat()
    }

    #[test]
    fn opaque_gray_and_rgb_files_give_their_rows() -> anyhow::Result<()> {
        for (image, color) in [
            (DynamicImage::from(GrayImage::new(5, 3)), RasterColor::Gray),
            (DynamicImage::from(RgbImage::new(5, 3)), RasterColor::Rgb),
        ] {
            let rows = PngRows::read(&png(image)?).expect("plain pixels");

            assert_eq!((rows.width, rows.height, rows.color), (5, 3, color));
            assert!(!rows.deflated.is_empty());
        }
        Ok(())
    }

    #[test]
    fn files_with_other_pixels_give_nothing() -> anyhow::Result<()> {
        let opaque = png(DynamicImage::from(RgbImage::new(5, 3)))?;
        let mut interlaced = opaque.clone();
        interlaced[28] = 1;
        let mut palette = opaque.clone();
        palette[25] = 3;

        for (case, bytes) in [
            ("alpha", png(DynamicImage::from(RgbaImage::new(5, 3)))?),
            ("sixteen bits", png(DynamicImage::new_rgb16(5, 3))?),
            ("interlaced", interlaced),
            ("palette", palette),
            ("one transparent color", with_chunk(&opaque, b"tRNS", &[])),
            ("turned", with_chunk(&opaque, b"eXIf", &exif(6))),
            ("cut short", opaque[..opaque.len() - 20].to_vec()),
            ("not a PNG", vec![0; 64]),
        ] {
            assert!(PngRows::read(&bytes).is_none(), "{case}");
        }
        assert!(PngRows::read(&with_chunk(&opaque, b"teXt", &[])).is_some());
        assert!(PngRows::read(&with_chunk(&opaque, b"eXIf", &exif(1))).is_some());
        Ok(())
    }

    #[test]
    fn pixels_with_ink_or_alpha_cannot_become_rows() {
        for color in [RasterColor::Rgba, RasterColor::Cmyk] {
            let raster = Raster::new(2, 2, color, vec![0; 16]);

            assert!(PngRows::encode_if_smaller(&raster).is_err());
        }
    }
}
