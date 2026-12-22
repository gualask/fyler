use serde::{Deserialize, Serialize};

use crate::modules::batch_compression::application::image::{
    StandaloneImageOutputMode, UnsupportedImageReason,
};
use crate::modules::batch_compression::application::pdf::PdfSkipReason;
use crate::modules::batch_compression::application::ports::SourceReadError;
use crate::shared::raster_compression::CompressionPreset;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BatchCompressionRequest {
    pub destination_path: String,
    pub files: Vec<BatchFileRequest>,
    pub settings: BatchCompressionSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BatchFileRequest {
    pub source_id: String,
    pub source_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BatchCompressionSettings {
    pub preset: CompressionPreset,
    pub image_output_mode: StandaloneImageOutputMode,
    pub jpeg_quality: Option<u8>,
    pub jpeg_background: [u8; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PixelDimensions {
    pub width: u32,
    pub height: u32,
}

impl From<(u32, u32)> for PixelDimensions {
    fn from((width, height): (u32, u32)) -> Self {
        Self { width, height }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum BatchFileStatus {
    Compressed,
    AlreadyOptimized,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum BatchSkipReason {
    UnsupportedFormat,
    AnimatedImage,
    ProtectedPdf,
    DigitallySignedPdf,
}

impl From<PdfSkipReason> for BatchSkipReason {
    fn from(reason: PdfSkipReason) -> Self {
        match reason {
            PdfSkipReason::Protected => Self::ProtectedPdf,
            PdfSkipReason::DigitallySigned => Self::DigitallySignedPdf,
        }
    }
}

impl From<UnsupportedImageReason> for BatchSkipReason {
    fn from(reason: UnsupportedImageReason) -> Self {
        match reason {
            UnsupportedImageReason::UnsupportedFormat => Self::UnsupportedFormat,
            UnsupportedImageReason::AnimatedImage => Self::AnimatedImage,
        }
    }
}

/// Why a file failed, as a stable name: the frontend owns the text shown for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum BatchFailureReason {
    SourceUnreadable,
    SourceTooLarge,
    OutputNotWritten,
    CompressionFailed,
}

impl From<SourceReadError> for BatchFailureReason {
    fn from(error: SourceReadError) -> Self {
        match error {
            SourceReadError::TooLarge => Self::SourceTooLarge,
            SourceReadError::Unreadable => Self::SourceUnreadable,
        }
    }
}

/// Why a file will have no output, when its selection already tells: a run is not asked for it.
/// It goes out by the name of the reason, whichever of the two it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum SelectionRefusal {
    Skip(BatchSkipReason),
    Failure(BatchFailureReason),
}

/// What a run did with one file. A value the file does not have is left out of the message: the
/// frontend reads a missing size as "no output", not as an output of zero bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BatchFileResult {
    pub source_id: String,
    pub source_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_path: Option<String>,
    pub status: BatchFileStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip_reason: Option<BatchSkipReason>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_reason: Option<BatchFailureReason>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_dimensions: Option<PixelDimensions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_dimensions: Option<PixelDimensions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_count: Option<u32>,
    /// How many images of a PDF should have been optimized and could not be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images_not_optimized: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BatchCompressionResult {
    pub files: Vec<BatchFileResult>,
}

#[cfg(test)]
mod tests {
    use super::{
        BatchFailureReason, BatchFileResult, BatchFileStatus, BatchSkipReason, SelectionRefusal,
    };

    #[test]
    fn a_file_with_no_output_goes_out_without_the_values_it_lacks() {
        let skipped = BatchFileResult {
            source_id: "source".to_string(),
            source_path: "source/file".to_string(),
            output_path: None,
            status: BatchFileStatus::Skipped,
            skip_reason: None,
            failure_reason: None,
            original_bytes: Some(5_000),
            output_bytes: None,
            original_dimensions: None,
            output_dimensions: None,
            page_count: None,
            images_not_optimized: None,
        };

        assert_eq!(
            serde_json::to_value(skipped).unwrap(),
            serde_json::json!({
                "sourceId": "source",
                "sourcePath": "source/file",
                "status": "skipped",
                "originalBytes": 5_000,
            })
        );
    }

    #[test]
    fn failure_reasons_keep_the_names_the_frontend_translates() {
        let cases = [
            (BatchFailureReason::SourceUnreadable, "sourceUnreadable"),
            (BatchFailureReason::SourceTooLarge, "sourceTooLarge"),
            (BatchFailureReason::OutputNotWritten, "outputNotWritten"),
            (BatchFailureReason::CompressionFailed, "compressionFailed"),
        ];

        for (reason, expected) in cases {
            assert_eq!(serde_json::to_value(reason).unwrap(), expected);
        }
    }

    #[test]
    fn a_refusal_goes_out_by_the_name_of_its_reason_alone() {
        let cases = [
            (
                SelectionRefusal::Skip(BatchSkipReason::AnimatedImage),
                "animatedImage",
            ),
            (
                SelectionRefusal::Failure(BatchFailureReason::SourceTooLarge),
                "sourceTooLarge",
            ),
        ];

        for (refusal, expected) in cases {
            assert_eq!(serde_json::to_value(refusal).unwrap(), expected);
        }
    }
}
