use serde::{Deserialize, Serialize};

use crate::shared::pdf::image_embedding::QuarterTurn;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompositionLayout {
    #[serde(rename = "a4-stacked-halves")]
    A4StackedHalves,
    #[serde(rename = "a4-side-by-side-halves")]
    A4SideBySideHalves,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompositionOutputFormat {
    #[default]
    Pdf,
    Jpeg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PreviewSourceKind {
    Image,
    PdfPageRaster,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSource {
    pub file_id: String,
    pub kind: PreviewSourceKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRegionInput {
    pub source: Option<PreviewSource>,
    pub rotation: QuarterTurn,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompositionRegions<T> {
    pub top: T,
    pub bottom: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewLayoutRequest {
    pub layout: CompositionLayout,
    pub regions: CompositionRegions<PreviewRegionInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRegion {
    pub file_id: String,
    pub rotation: QuarterTurn,
}

/// What an export asks for its two images: the preset decides the resolution, and a quality
/// chosen with it decides the compression; missing leaves the quality automatic.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageOptimizationOptions {
    pub preset: crate::shared::raster_compression::CompressionPreset,
    pub jpeg_quality: Option<u8>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageCompositionExportRequest {
    pub output_path: String,
    pub output_format: CompositionOutputFormat,
    pub layout: CompositionLayout,
    pub regions: CompositionRegions<ExportRegion>,
    pub optimization: ImageOptimizationOptions,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageCompositionResult {
    pub page_count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rect {
    pub x_pt: f64,
    pub y_pt: f64,
    pub width_pt: f64,
    pub height_pt: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionPreviewLayout {
    pub region_rect: Rect,
    pub draw_rect: Option<Rect>,
    pub rotation: QuarterTurn,
    pub clip_rect: Option<Rect>,
    pub effective_dpi: Option<f64>,
    pub quality_warning: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompositionPreviewLayout {
    pub layout: CompositionLayout,
    pub page_rect: Rect,
    pub regions: CompositionRegions<RegionPreviewLayout>,
}

#[cfg(test)]
mod tests {
    use super::{
        CompositionLayout, CompositionOutputFormat, ImageOptimizationOptions, QuarterTurn,
    };
    use crate::shared::raster_compression::CompressionPreset;

    #[test]
    fn contract_serializes_layout_and_rotation() {
        assert_eq!(
            serde_json::to_value(CompositionLayout::A4StackedHalves).unwrap(),
            "a4-stacked-halves"
        );
        assert_eq!(
            serde_json::to_value(CompositionLayout::A4SideBySideHalves).unwrap(),
            "a4-side-by-side-halves"
        );
        assert_eq!(serde_json::to_value(QuarterTurn::Clockwise270).unwrap(), 3);
        assert_eq!(
            serde_json::to_value(CompositionOutputFormat::Jpeg).unwrap(),
            "jpeg"
        );
        assert!(serde_json::from_value::<QuarterTurn>(serde_json::json!(4)).is_err());
    }

    #[test]
    fn optimization_contract_deserializes_named_profile() {
        let options: ImageOptimizationOptions =
            serde_json::from_value(serde_json::json!({ "preset": "compact" }))
                .expect("named profile should deserialize");
        assert_eq!(options.preset, CompressionPreset::Compact);
        assert_eq!(options.jpeg_quality, None);
    }

    #[test]
    fn optimization_contract_requires_a_preset() {
        let result = serde_json::from_value::<ImageOptimizationOptions>(
            serde_json::json!({ "jpegQuality": 85 }),
        );

        assert!(result.is_err());
    }
}
