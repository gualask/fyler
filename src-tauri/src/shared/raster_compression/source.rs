//! Source images: the format of a file, and its pixels, turned upright and within the shared
//! decode budget.

use std::borrow::Cow;
use std::fs::File;
use std::io::{BufRead, BufReader, Cursor, Seek};

use anyhow::{Context, Result};
use image::{DynamicImage, ImageFormat, ImageReader};

use super::ColorProfile;

mod gate;
mod generic;
mod jpeg;
mod limits;
mod metadata;
mod tiff;
mod webp;

use gate::DecodePermit;
pub(super) use gate::MAX_CONCURRENT_DECODES;
pub(crate) use gate::{DecodeEntry, enter_image_decode};
use generic::load_generic_source_image;
use jpeg::load_jpeg_source_image;
pub(super) use limits::{MAX_IMAGE_DIMENSION, validate_image_dimensions};
pub(crate) use limits::{
    MAX_RASTER_DECODE_BYTES, is_image_too_large, max_source_image_bytes, validate_raster_layout,
};
use limits::{
    image_decode_limits, read_source_file, validate_source_byte_size, validate_source_file_size,
};
pub(super) use metadata::exif_orientation;
pub(crate) use metadata::{is_animated_image, read_source_image_header, source_image_dimensions};
pub(crate) use tiff::is_multi_page_tiff;
pub(super) use webp::load_reduced_webp;
use webp::load_webp_source_image;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceImageFormat {
    Jpeg,
    Png,
    WebP,
    Bmp,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Workflow-neutral metadata about a source image.
pub(crate) struct SourceImageDescriptor {
    pub(crate) format: SourceImageFormat,
    pub(crate) has_alpha: bool,
    /// The size of the source once oriented, also when it is decoded smaller.
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// The profile of the decoded pixels. Without one they are read as sRGB.
    pub(crate) color_profile: Option<ColorProfile>,
    /// The profile of the samples in the file, also when the decode converted them to sRGB.
    pub(crate) stored_profile: Option<ColorProfile>,
}

/// A decoded source, with the share of the decode budget its pixels take while they are used.
pub(super) type LoadedImage = (DynamicImage, SourceImageDescriptor, DecodePermit<'static>);

/// Loads a source with the decoder of its format.
///
/// `content` gives the whole encoded source, for the decoders that need it in memory. `target`
/// takes the size of the oriented source. Only a JPEG is loaded smaller than it is, and never
/// below the target: the operation resizes what is left.
fn load_by_format<'a, R: BufRead + Seek>(
    reader: ImageReader<R>,
    content: impl FnOnce() -> Result<Cow<'a, [u8]>>,
    entry: DecodeEntry<'static>,
    target: impl FnOnce(u32, u32) -> Option<(u32, u32)>,
) -> Result<LoadedImage> {
    match reader.format() {
        Some(ImageFormat::WebP) => load_webp_source_image(&content()?, entry, |_, _| None),
        Some(ImageFormat::Jpeg) => load_jpeg_source_image(&content()?, entry, target),
        _ => load_generic_source_image(reader, entry),
    }
}

type SourceReader = ImageReader<BufReader<File>>;

/// Opens a source for decoding, with its format read from its content.
///
/// The file name says the format only when the content matches none the reader knows.
fn open_source_reader(path: &str) -> Result<SourceReader> {
    validate_source_file_size(path, None)?;
    let mut reader = ImageReader::open(path)
        .context("Failed to open image")?
        .with_guessed_format()
        .context("Failed to detect image format")?;
    reader.limits(image_decode_limits());
    Ok(reader)
}

/// Loads a source file for an operation that needs it no larger than `target` says.
pub(super) fn load_source_image(
    path: &str,
    entry: DecodeEntry<'static>,
    target: impl FnOnce(u32, u32) -> Option<(u32, u32)>,
) -> Result<LoadedImage> {
    let reader = open_source_reader(path)?;
    let format = reader.format();
    let content = || read_source_file(path, format).map(Cow::Owned);
    load_by_format(reader, content, entry, target)
}

/// Loads a source already in memory, like [`load_source_image`].
fn load_source_image_bytes(
    bytes: &[u8],
    format: ImageFormat,
    entry: DecodeEntry<'static>,
    target: impl FnOnce(u32, u32) -> Option<(u32, u32)>,
) -> Result<LoadedImage> {
    validate_source_byte_size(u64::try_from(bytes.len()).unwrap_or(u64::MAX), Some(format))?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(image_decode_limits());
    load_by_format(reader, || Ok(Cow::Borrowed(bytes)), entry, target)
}

/// Reads which format a source holds, from its content rather than its name.
pub(crate) fn source_image_format(path: &str) -> Result<SourceImageFormat> {
    Ok(source_format(open_source_reader(path)?.format()))
}

/// A source file that could not be opened or decoded, as opposed to a failure of the operation on
/// its image. Its text leaves the path out: it can end up in a bug report.
#[derive(Debug, thiserror::Error)]
#[error("the source image cannot be read")]
struct UnreadableSource {
    path: String,
}

/// The path of the source file that an operation failed to read, when that is why it failed.
pub(crate) fn unreadable_source_path(error: &anyhow::Error) -> Option<&str> {
    error
        .downcast_ref::<UnreadableSource>()
        .map(|unreadable| unreadable.path.as_str())
}

/// Runs a complete source-image operation within the process-wide decode budget.
///
/// `target` is the size the operation reduces the image to, for the one of the source. The image
/// comes at that size or larger. It keeps its share of the budget while the operation converts,
/// resizes, and encodes it, where most temporary copies exist.
pub(crate) fn with_source_image<T>(
    path: &str,
    target: impl FnOnce(u32, u32) -> Option<(u32, u32)>,
    operation: impl FnOnce(DynamicImage, SourceImageDescriptor) -> Result<T>,
) -> Result<T> {
    let (image, descriptor, _permit) = load_source_image(path, enter_image_decode(), target)
        .with_context(|| UnreadableSource {
            path: path.to_string(),
        })?;
    operation(image, descriptor)
}

/// Runs an operation on a source that the caller read itself, like [`with_source_image`].
///
/// The caller takes `entry` before it reads the source: that keeps the bytes of many sources from
/// waiting in memory for their turn.
pub(crate) fn with_source_image_bytes<T>(
    entry: DecodeEntry<'static>,
    bytes: &[u8],
    format: ImageFormat,
    target: impl FnOnce(u32, u32) -> Option<(u32, u32)>,
    operation: impl FnOnce(DynamicImage, SourceImageDescriptor) -> Result<T>,
) -> Result<T> {
    let (image, descriptor, _permit) = load_source_image_bytes(bytes, format, entry, target)?;
    operation(image, descriptor)
}

fn source_format(format: Option<ImageFormat>) -> SourceImageFormat {
    match format {
        Some(ImageFormat::Jpeg) => SourceImageFormat::Jpeg,
        Some(ImageFormat::Png) => SourceImageFormat::Png,
        Some(ImageFormat::WebP) => SourceImageFormat::WebP,
        Some(ImageFormat::Bmp) => SourceImageFormat::Bmp,
        _ => SourceImageFormat::Other,
    }
}

#[cfg(test)]
mod tests;
