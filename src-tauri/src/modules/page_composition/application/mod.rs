//! Page composition contracts, layout geometry and the PDF and JPEG export use case.

mod contracts;
mod export;
#[cfg(test)]
mod export_tests;
mod geometry;
mod pdf_export;
mod ports;
mod progress;
mod raster_export;

pub(crate) use contracts::{
    CompositionPreviewLayout, PageCompositionExportRequest, PageCompositionResult,
    PreviewLayoutRequest,
};
pub(crate) use export::export_page_composition;
pub(crate) use geometry::preview_layout;
pub(crate) use ports::{GeneratedRasterStore, PageCompositionOutputWriter};
pub(crate) use progress::ProgressSink;
