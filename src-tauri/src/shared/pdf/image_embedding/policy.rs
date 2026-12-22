use super::ImageEmbeddingOptions;

use crate::shared::raster_compression::{
    AUTOMATIC_LOSSY_QUALITY, CompressionPreset, SourceImageDescriptor, SourceImageFormat,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Output encoding used when embedding an image into the exported PDF.
pub enum PdfImageEncoding {
    /// Keep every pixel as it is, compressed without loss.
    Lossless,
    /// Encode to JPEG at the specified quality.
    Jpeg { quality: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Decision produced by the policy layer about how to embed an image.
pub struct ImageEmbedDecision {
    /// Whether alpha should be flattened against a white background: the page is white, so the image
    /// looks as it would with its transparency. Batch compression lets the user pick the color,
    /// because its JPEG can end up on any background.
    pub flatten_alpha: bool,
    pub encoding: PdfImageEncoding,
}

/// Whether a source of this format keeps its exact pixels under a preset.
///
/// `Original` and `Light` keep the class of the source: only a source that was lossy already is
/// encoded as JPEG. `Balanced` and `Compact` encode every image as JPEG.
///
/// This is about image files, whose format somebody chose. `Light` does turn a large raw image that
/// is already inside a PDF into a JPEG (`should_auto_jpeg_raw` in the optimizer): it is there by the
/// choice of the program that wrote the PDF.
pub fn stays_lossless(format: SourceImageFormat, preset: CompressionPreset) -> bool {
    matches!(
        preset,
        CompressionPreset::Original | CompressionPreset::Light
    ) && !matches!(format, SourceImageFormat::Jpeg | SourceImageFormat::WebP)
}

/// Chooses how a source image should be embedded into the output PDF.
///
/// A quality chosen with the preset is the JPEG quality; `Original` takes none.
pub fn decide_image_embed(
    descriptor: &SourceImageDescriptor,
    opts: &ImageEmbeddingOptions,
) -> ImageEmbedDecision {
    let encoding = if stays_lossless(descriptor.format, opts.preset) {
        PdfImageEncoding::Lossless
    } else {
        let quality = opts
            .jpeg_quality
            .filter(|_| opts.preset != CompressionPreset::Original)
            .unwrap_or(AUTOMATIC_LOSSY_QUALITY);
        PdfImageEncoding::Jpeg { quality }
    };
    ImageEmbedDecision {
        flatten_alpha: descriptor.has_alpha,
        encoding,
    }
}

#[cfg(test)]
mod tests {
    use super::{ImageEmbedDecision, PdfImageEncoding, decide_image_embed};
    use crate::shared::pdf::image_embedding::ImageEmbeddingOptions;
    use crate::shared::raster_compression::{
        CompressionPreset, SourceImageDescriptor, SourceImageFormat,
    };

    fn descriptor(format: SourceImageFormat, has_alpha: bool) -> SourceImageDescriptor {
        SourceImageDescriptor {
            format,
            has_alpha,
            width: 1600,
            height: 900,
            color_profile: None,
            stored_profile: None,
        }
    }

    #[test]
    fn original_preserves_lossy_class_with_jpeg() {
        assert_eq!(
            decide_image_embed(
                &descriptor(SourceImageFormat::Jpeg, false),
                &ImageEmbeddingOptions::original(),
            ),
            ImageEmbedDecision {
                flatten_alpha: false,
                encoding: PdfImageEncoding::Jpeg { quality: 92 },
            }
        );
    }

    #[test]
    fn original_keeps_lossless_sources_lossless() {
        assert_eq!(
            decide_image_embed(
                &descriptor(SourceImageFormat::Png, false),
                &ImageEmbeddingOptions::original(),
            ),
            ImageEmbedDecision {
                flatten_alpha: false,
                encoding: PdfImageEncoding::Lossless,
            }
        );
    }

    #[test]
    fn light_keeps_lossless_sources_lossless() {
        assert_eq!(
            decide_image_embed(
                &descriptor(SourceImageFormat::Png, false),
                &ImageEmbeddingOptions {
                    preset: CompressionPreset::Light,
                    jpeg_quality: None,
                    target_dpi: Some(220),
                },
            ),
            ImageEmbedDecision {
                flatten_alpha: false,
                encoding: PdfImageEncoding::Lossless,
            }
        );
    }

    #[test]
    fn balanced_flattens_alpha_and_uses_jpeg() {
        assert_eq!(
            decide_image_embed(
                &descriptor(SourceImageFormat::Png, true),
                &ImageEmbeddingOptions {
                    preset: CompressionPreset::Balanced,
                    jpeg_quality: None,
                    target_dpi: Some(170),
                },
            ),
            ImageEmbedDecision {
                flatten_alpha: true,
                encoding: PdfImageEncoding::Jpeg { quality: 92 },
            }
        );
    }

    #[test]
    fn a_quality_chosen_with_balanced_is_the_jpeg_quality() {
        assert_eq!(
            decide_image_embed(
                &descriptor(SourceImageFormat::Png, true),
                &ImageEmbeddingOptions {
                    preset: CompressionPreset::Balanced,
                    jpeg_quality: Some(77),
                    target_dpi: Some(170),
                },
            ),
            ImageEmbedDecision {
                flatten_alpha: true,
                encoding: PdfImageEncoding::Jpeg { quality: 77 },
            }
        );
    }

    #[test]
    fn manual_quality_overrides_named_preset_without_changing_light_source_class() {
        assert_eq!(
            decide_image_embed(
                &descriptor(SourceImageFormat::Jpeg, false),
                &ImageEmbeddingOptions {
                    preset: CompressionPreset::Light,
                    jpeg_quality: Some(85),
                    target_dpi: Some(220),
                },
            ),
            ImageEmbedDecision {
                flatten_alpha: false,
                encoding: PdfImageEncoding::Jpeg { quality: 85 },
            }
        );
        assert_eq!(
            decide_image_embed(
                &descriptor(SourceImageFormat::Png, false),
                &ImageEmbeddingOptions {
                    preset: CompressionPreset::Light,
                    jpeg_quality: Some(85),
                    target_dpi: Some(220),
                },
            ),
            ImageEmbedDecision {
                flatten_alpha: false,
                encoding: PdfImageEncoding::Lossless,
            }
        );
    }
}
