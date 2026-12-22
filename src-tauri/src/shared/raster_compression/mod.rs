//! Workflow-neutral raster decoding and transformation primitives.

mod alpha;
mod color_profile;
mod decode;
mod file_codecs;
mod jpeg;
mod png_rows;
mod prepare_ahead;
mod preview;
mod profile;
mod raster;
mod resize;
mod savings;
mod source;
#[cfg(test)]
pub(crate) mod test_images;

pub(crate) use alpha::{flatten_to_rgb, flatten_to_white, flatten_to_white_rgb};
pub(crate) use color_profile::{ColorProfile, ProfiledSamples};
pub(crate) use decode::{JpegSource, decode_jpeg};
pub(crate) use file_codecs::{encode_bmp, encode_png, encode_webp};
pub(crate) use jpeg::{JpegColor, encode_jpeg, encode_jpeg_file};
pub(crate) use png_rows::PngRows;
pub(crate) use prepare_ahead::prepare_ahead;
pub(crate) use preview::generate_image_preview;
pub(crate) use profile::{
    AUTOMATIC_LOSSY_QUALITY, CompressionPreset, ResolvedPageProfile, resolve_page_profile,
};
pub(crate) use raster::{Raster, RasterColor};
pub(crate) use savings::should_keep_original;
pub(crate) use source::{
    DecodeEntry, MAX_RASTER_DECODE_BYTES, SourceImageDescriptor, SourceImageFormat,
    enter_image_decode, is_animated_image, is_image_too_large, is_multi_page_tiff,
    max_source_image_bytes, read_source_image_header, source_image_dimensions, source_image_format,
    unreadable_source_path, validate_raster_layout, with_source_image, with_source_image_bytes,
};
