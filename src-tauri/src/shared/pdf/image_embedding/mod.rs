//! Workflow-neutral image layout, rotation, and PDF embedding.
//!
//! This module owns the image-export vocabulary its implementation uses. A workflow's own wire
//! values are translated at its boundary before crossing into this module; `QuarterTurn` is the
//! one value the workflows read from the wire as it is.

mod document_profiles;
mod encode;
mod image_page;
mod layout;
mod page_content;
mod policy;
mod positioned_page;
mod quarter_turn;
mod xobject;

use crate::shared::raster_compression::{CompressionPreset, ResolvedPageProfile};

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
    pub preset: CompressionPreset,
    pub jpeg_quality: Option<u8>,
    pub target_dpi: Option<u16>,
}

impl From<ResolvedPageProfile> for ImageEmbeddingOptions {
    fn from(profile: ResolvedPageProfile) -> Self {
        Self {
            preset: profile.preset,
            jpeg_quality: profile.jpeg_quality,
            target_dpi: profile.target_dpi,
        }
    }
}

#[cfg(test)]
impl ImageEmbeddingOptions {
    /// What the `Original` preset resolves to: every image is embedded as it is.
    pub(crate) fn original() -> Self {
        crate::shared::raster_compression::resolve_page_profile(CompressionPreset::Original, None)
            .into()
    }
}

pub(crate) use document_profiles::DocumentProfiles;
pub(crate) use image_page::{ImagePage, append_image_page, prepare_image_page};
pub(crate) use layout::{ImageExportPreviewLayout, image_export_preview_layout};
pub(crate) use page_content::PdfRect;
pub(crate) use positioned_page::{PositionedImage, append_positioned_images_as_page};
pub use quarter_turn::QuarterTurn;

#[cfg(test)]
mod tests;
