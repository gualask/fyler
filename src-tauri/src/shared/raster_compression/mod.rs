//! Workflow-neutral raster decoding and transformation primitives.

mod alpha;
mod decode;
mod file_codecs;
mod jpeg;
mod preview;
mod profile;
mod raster;
mod resize;
mod savings;
mod source;

pub(crate) use alpha::{flatten_to_rgb, flatten_to_white_rgb};
pub(crate) use decode::decode_jpeg;
pub(crate) use file_codecs::{encode_bmp, encode_png, encode_webp};
pub(crate) use jpeg::{JpegColor, encode_jpeg};
pub(crate) use preview::generate_image_preview;
pub(crate) use profile::{AUTOMATIC_LOSSY_QUALITY, CompressionPreset, resolve_page_profile};
pub(crate) use raster::{Raster, RasterColor};
pub(crate) use savings::should_keep_original;
pub(crate) use source::{
    MAX_RASTER_DECODE_BYTES, SourceImageDescriptor, SourceImageFormat, source_image_dimensions,
    source_image_format, source_image_requires_orientation, validate_raster_layout,
    with_source_image, with_source_image_bytes,
};
