//! Workflow-neutral image layout, rotation, and PDF embedding.
//!
//! This module owns the image-export vocabulary its implementation uses. A workflow's own wire
//! values are translated at its boundary before crossing into this module; `QuarterTurn` is the
//! one value the workflows read from the wire as it is.

mod document_profiles;
mod encode;
mod image_page;
mod layout;
mod policy;
mod positioned_page;
mod quarter_turn;
mod rotate;
mod xobject;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
/// Layout rule for embedding a single image as a PDF page.
pub enum ImageFit {
    #[default]
    Fit,
    Contain,
    Cover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Image embedding policy supplied by the owning workflow.
pub struct ImageEmbeddingOptions {
    pub preset: crate::shared::raster_compression::CompressionPreset,
    pub jpeg_quality: Option<u8>,
    pub target_dpi: Option<u16>,
}

#[cfg(test)]
impl ImageEmbeddingOptions {
    /// What the `Original` preset resolves to: every image is embedded as it is.
    pub(crate) fn original() -> Self {
        Self {
            preset: crate::shared::raster_compression::CompressionPreset::Original,
            jpeg_quality: None,
            target_dpi: None,
        }
    }
}

pub(crate) use crate::shared::raster_compression::{
    SourceImageFormat, source_image_dimensions, source_image_format, with_source_image,
};
pub(crate) use document_profiles::DocumentProfiles;
use encode::prepare_pdf_image;
pub(crate) use image_page::{ImagePage, append_image_page, prepare_image_page};
pub(crate) use layout::{ImageExportPreviewLayout, image_export_preview_layout};
pub(crate) use policy::decide_image_embed;
pub(crate) use positioned_page::{PdfRect, PositionedImage, append_positioned_images_as_page};
pub use quarter_turn::QuarterTurn;
pub(crate) use rotate::rotated_dimensions;

#[cfg(test)]
mod tests;
