use std::collections::HashMap;

use crate::shared::pdf::image_embedding::QuarterTurn;

/// Layout rule for embedding a single imported image as a PDF page.
///
/// This is part of the merge wire contract. The image-embedding capability has its own
/// workflow-neutral `ImageFit` input and the merge boundary maps this value explicitly.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageFit {
    #[default]
    Fit,
    Contain,
    Cover,
}

/// A single item in the export sequence.
#[derive(serde::Serialize, serde::Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ExportItem {
    /// A single page from a PDF source.
    Pdf {
        #[serde(rename = "fileId")]
        file_id: String,
        #[serde(rename = "pageNum")]
        /// 1-based page number in the source PDF.
        page_num: u32,
    },
    /// A single image source (always exports as a single page).
    Image {
        #[serde(rename = "fileId")]
        file_id: String,
    },
}

/// Per-source edits applied by the user.
///
/// `revision` is bumped on every edit to make cache invalidation easy on the frontend.
#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
pub struct FileEdits {
    #[serde(default)]
    pub revision: u32,
    #[serde(rename = "pageRotations", default)]
    /// Sparse map of per-page rotations in quarter-turns (`0..=3`).
    pub page_rotations: HashMap<u32, QuarterTurn>,
    #[serde(rename = "imageRotation", default)]
    /// Image rotation in quarter-turns (`0..=3`).
    pub image_rotation: QuarterTurn,
}

/// What an export asks for the images it embeds and the images of its PDF pages.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct OptimizeOptions {
    /// Named profile: it decides the resolution, and `Original` leaves every image as it is.
    pub preset: crate::shared::raster_compression::CompressionPreset,
    #[serde(rename = "jpegQuality")]
    /// JPEG quality in `1..=100` chosen with the preset; missing leaves the quality automatic.
    pub jpeg_quality: Option<u8>,
}

/// Export request emitted by the frontend.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct MergeRequest {
    /// Final ordered list of pages to export.
    pub pages: Vec<ExportItem>,
    #[serde(default)]
    /// Edits keyed by `file_id`.
    pub edits: HashMap<String, FileEdits>,
    #[serde(rename = "outputPath")]
    /// Destination file path chosen by the user.
    pub output_path: String,
    #[serde(rename = "imageFit", default)]
    /// Layout rule applied when an imported image becomes a PDF page.
    pub image_fit: ImageFit,
    /// Image optimization settings.
    pub optimize: OptimizeOptions,
}

/// Export result returned to the frontend.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct MergeResult {
    #[serde(rename = "optimizationFailedCount")]
    /// Number of images that failed optimization but did not abort the export.
    pub optimization_failed_count: usize,
    #[serde(rename = "hasSignedSources")]
    /// Whether the export used pages of a digitally signed PDF, whose signatures do not hold in it.
    pub has_signed_sources: bool,
}

#[cfg(test)]
mod tests {
    use super::{ImageFit, MergeRequest, QuarterTurn};
    use crate::shared::raster_compression::CompressionPreset;

    #[test]
    fn merge_request_reads_rotations_as_quarter_turn_steps() {
        let request: MergeRequest = serde_json::from_value(serde_json::json!({
            "pages": [],
            "edits": {
                "pdf": { "pageRotations": { "2": 1 } },
                "image": { "imageRotation": 3 }
            },
            "outputPath": "/tmp/fyler-test-output.pdf",
            "optimize": { "preset": "light" }
        }))
        .expect("rotations are sent as numbers of quarter turns");

        assert_eq!(
            request.edits["pdf"].page_rotations.get(&2),
            Some(&QuarterTurn::Clockwise90)
        );
        assert_eq!(
            request.edits["image"].image_rotation,
            QuarterTurn::Clockwise270
        );
    }

    #[test]
    fn merge_request_rejects_a_rotation_outside_the_four_quarter_turns() {
        let result = serde_json::from_value::<MergeRequest>(serde_json::json!({
            "pages": [],
            "edits": { "image": { "imageRotation": 4 } },
            "outputPath": "/tmp/fyler-test-output.pdf",
            "optimize": { "preset": "light" }
        }));

        assert!(result.is_err());
    }

    #[test]
    fn merge_request_defaults_missing_image_fit_to_fit() {
        let request: MergeRequest = serde_json::from_value(serde_json::json!({
            "pages": [],
            "edits": {},
            "outputPath": "/tmp/fyler-test-output.pdf",
            "optimize": { "preset": "light" }
        }))
        .expect("missing imageFit should use the backend default");

        assert_eq!(request.image_fit, ImageFit::Fit);
    }

    #[test]
    fn merge_request_deserializes_named_compression_profile() {
        let request: MergeRequest = serde_json::from_value(serde_json::json!({
            "pages": [],
            "edits": {},
            "outputPath": "/tmp/fyler-test-output.pdf",
            "optimize": { "preset": "balanced" }
        }))
        .expect("named preset should deserialize");

        assert_eq!(request.optimize.preset, CompressionPreset::Balanced);
        assert_eq!(request.optimize.jpeg_quality, None);
    }

    #[test]
    fn merge_request_requires_a_preset() {
        let without_options = serde_json::from_value::<MergeRequest>(serde_json::json!({
            "pages": [],
            "edits": {},
            "outputPath": "/tmp/fyler-test-output.pdf"
        }));
        let without_preset = serde_json::from_value::<MergeRequest>(serde_json::json!({
            "pages": [],
            "edits": {},
            "outputPath": "/tmp/fyler-test-output.pdf",
            "optimize": { "jpegQuality": 80 }
        }));

        assert!(without_options.is_err());
        assert!(without_preset.is_err());
    }

    #[test]
    fn merge_request_rejects_unknown_image_fit() {
        let result = serde_json::from_value::<MergeRequest>(serde_json::json!({
            "pages": [],
            "edits": {},
            "outputPath": "/tmp/fyler-test-output.pdf",
            "imageFit": "sideways",
            "optimize": { "preset": "light" }
        }));

        assert!(result.is_err());
    }

    #[test]
    fn merge_request_deserializes_known_image_fit() {
        let request: MergeRequest = serde_json::from_value(serde_json::json!({
            "pages": [],
            "edits": {},
            "outputPath": "/tmp/fyler-test-output.pdf",
            "imageFit": "contain",
            "optimize": { "preset": "light" }
        }))
        .expect("known imageFit should deserialize");

        assert_eq!(request.image_fit, ImageFit::Contain);
    }
}
