use std::borrow::Cow;
use std::io::{BufRead, Cursor, Seek};

use anyhow::{Context, Result};
use image::{
    ImageDecoder, ImageFormat, ImageReader, codecs::png::PngDecoder, metadata::Orientation,
};

use super::limits::{image_decode_limits, read_source_file, validate_image_dimensions};
use super::webp::{webp_info, webp_orientation};
use super::{enter_image_decode, open_source_reader};

/// What a source tells before it is decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SourceImageHeader {
    /// The size once oriented.
    pub(crate) dimensions: (u32, u32),
    /// Whether a PNG or a WebP holds other pictures after the first.
    pub(crate) is_animated: bool,
}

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

fn decoder_dimensions(mut decoder: impl ImageDecoder) -> Result<(u32, u32)> {
    let (width, height) = decoder.dimensions();
    validate_image_dimensions(width, height)?;
    let orientation = decoder
        .orientation()
        .context("Failed to read image orientation")?;
    Ok(oriented_dimensions((width, height), orientation))
}

const NO_DECODER: &str = "Failed to initialize image decoder";

/// A source opened to read what comes before its pixels, by what reads it for its format.
enum OpenHeader<'a, R: BufRead + Seek> {
    WebP {
        bytes: Cow<'a, [u8]>,
        info: webpx::ImageInfo,
    },
    Png(Box<PngDecoder<R>>),
    Other(ImageReader<R>),
}

impl<'a, R: BufRead + Seek> OpenHeader<'a, R> {
    /// `content` gives the whole encoded source, for a format that needs it in memory.
    fn open(
        reader: ImageReader<R>,
        content: impl FnOnce() -> Result<Cow<'a, [u8]>>,
    ) -> Result<Self> {
        match reader.format() {
            Some(ImageFormat::WebP) => {
                let bytes = content()?;
                let info = webp_info(&bytes)?;
                Ok(Self::WebP { bytes, info })
            }
            Some(ImageFormat::Png) => {
                PngDecoder::with_limits(reader.into_inner(), image_decode_limits())
                    .context(NO_DECODER)
                    .map(|decoder| Self::Png(Box::new(decoder)))
            }
            _ => Ok(Self::Other(reader)),
        }
    }

    /// Whether the source holds other pictures after the first. Only a PNG and a WebP say it here.
    fn is_animated(&self) -> Result<bool> {
        match self {
            Self::WebP { info, .. } => Ok(info.has_animation),
            Self::Png(decoder) => Ok(decoder.is_apng()?),
            Self::Other(_) => Ok(false),
        }
    }

    /// The size once oriented.
    fn dimensions(self) -> Result<(u32, u32)> {
        match self {
            Self::WebP { bytes, info } => Ok(oriented_dimensions(
                (info.width, info.height),
                webp_orientation(&bytes)?,
            )),
            Self::Png(decoder) => decoder_dimensions(*decoder),
            Self::Other(reader) => decoder_dimensions(reader.into_decoder().context(NO_DECODER)?),
        }
    }
}

/// Reads a source up to its pixels, in the turn of a decode, since it may read the whole file.
pub(crate) fn read_source_image_header(path: &str) -> Result<SourceImageHeader> {
    let _entry = enter_image_decode();
    let reader = open_source_reader(path)?;
    let format = reader.format();
    let header = OpenHeader::open(reader, || read_source_file(path, format).map(Cow::Owned))?;
    Ok(SourceImageHeader {
        is_animated: header.is_animated()?,
        dimensions: header.dimensions()?,
    })
}

pub(crate) fn source_image_dimensions(path: &str) -> Result<(u32, u32)> {
    Ok(read_source_image_header(path)?.dimensions)
}

/// The [`SourceImageHeader::is_animated`] of a source already in memory.
pub(crate) fn is_animated_image(bytes: &[u8], format: ImageFormat) -> Result<bool> {
    let reader = ImageReader::with_format(Cursor::new(bytes), format);
    OpenHeader::open(reader, || Ok(Cow::Borrowed(bytes)))?.is_animated()
}
