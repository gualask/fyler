//! Standalone compression of one image file for a batch run.

mod profile;

use anyhow::Result;
use image::{DynamicImage, ImageFormat};
use serde::{Deserialize, Serialize};

use crate::shared::raster_compression::{
    AUTOMATIC_LOSSY_QUALITY, ColorProfile, CompressionPreset, DecodeEntry, Raster,
    SourceImageDescriptor, encode_bmp, encode_jpeg_file, encode_png, encode_webp, flatten_to_rgb,
    is_animated_image, is_image_too_large, should_keep_original, with_source_image_bytes,
};

use profile::{ResolvedStandaloneProfile, resolve_standalone_profile};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum StandaloneImageOutputMode {
    ConvertToJpeg,
    KeepSourceFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RasterFileFormat {
    Jpeg,
    Png,
    WebP,
    Bmp,
}

/// How many leading bytes of a file are enough to tell its format.
pub(crate) const RASTER_SIGNATURE_BYTES: usize = 16;

/// The names one image format goes by.
struct FormatNames {
    /// What the decoder calls it when it reads a file's leading bytes.
    decoder: ImageFormat,
    /// The extension an output takes.
    extension: &'static str,
    /// The other spellings a source name may carry.
    other_extensions: &'static [&'static str],
}

impl RasterFileFormat {
    /// The image formats batch compression takes: the ones it can also write, since an output may
    /// keep the format of its source. The other workflows only read an image, so they take more.
    const ALL: [Self; 4] = [Self::Jpeg, Self::Png, Self::WebP, Self::Bmp];

    /// The one place that says how a format is named. The file picker, the format a name claims,
    /// the format a content holds and the extension of an output all read it.
    const fn names(self) -> FormatNames {
        match self {
            Self::Jpeg => FormatNames {
                decoder: ImageFormat::Jpeg,
                extension: "jpg",
                other_extensions: &["jpeg"],
            },
            Self::Png => FormatNames {
                decoder: ImageFormat::Png,
                extension: "png",
                other_extensions: &[],
            },
            Self::WebP => FormatNames {
                decoder: ImageFormat::WebP,
                extension: "webp",
                other_extensions: &[],
            },
            Self::Bmp => FormatNames {
                decoder: ImageFormat::Bmp,
                extension: "bmp",
                other_extensions: &[],
            },
        }
    }

    pub(crate) fn decoder(self) -> ImageFormat {
        self.names().decoder
    }

    pub(crate) fn extension(self) -> &'static str {
        self.names().extension
    }

    /// Every extension that names this format on a source, the output's own first.
    fn source_extensions(self) -> impl Iterator<Item = &'static str> {
        let names = self.names();
        std::iter::once(names.extension).chain(names.other_extensions.iter().copied())
    }

    /// Every extension that names a supported image.
    pub(crate) fn all_source_extensions() -> impl Iterator<Item = &'static str> {
        Self::ALL.into_iter().flat_map(Self::source_extensions)
    }

    /// The format a lowercase file extension claims, when it is a supported one.
    pub(crate) fn from_extension(extension: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| {
            format
                .source_extensions()
                .any(|candidate| candidate == extension)
        })
    }

    fn from_decoder(decoder: ImageFormat) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|format| format.decoder() == decoder)
    }

    /// The format a file really holds, read from its leading bytes rather than its name.
    pub(crate) fn from_content(bytes: &[u8]) -> Option<Self> {
        image::guess_format(bytes).ok().and_then(Self::from_decoder)
    }
}

#[derive(Debug)]
pub(crate) struct StandaloneImageRequest<'a> {
    pub source_bytes: &'a [u8],
    pub preset: CompressionPreset,
    pub output_mode: StandaloneImageOutputMode,
    pub jpeg_quality: Option<u8>,
    pub jpeg_background: [u8; 3],
}

#[derive(Debug)]
pub(crate) struct StandaloneImageOutput {
    pub bytes: Vec<u8>,
    pub format: RasterFileFormat,
    pub original_dimensions: (u32, u32),
    pub output_dimensions: (u32, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnsupportedImageReason {
    UnsupportedFormat,
    /// An output would keep only the first picture. The other workflows make a page of an image,
    /// which can show no more than that one.
    AnimatedImage,
}

#[derive(Debug)]
pub(crate) enum StandaloneImageResult {
    Compressed(StandaloneImageOutput),
    AlreadyOptimized(StandaloneImageOutput),
    Unsupported {
        reason: UnsupportedImageReason,
    },
    /// The image is over a limit of what is decoded.
    TooLarge,
    Failed,
}

/// The format of an image that has an output, or why it has none. The selection of a file and its
/// run both ask here, each with its own way to read the image.
///
/// `content` needs only the first [`RASTER_SIGNATURE_BYTES`] of the file.
pub(crate) fn admit_image(
    content: &[u8],
    is_animated: impl FnOnce(ImageFormat) -> Result<bool>,
) -> Result<Result<RasterFileFormat, UnsupportedImageReason>> {
    let Some(format) = RasterFileFormat::from_content(content) else {
        return Ok(Err(UnsupportedImageReason::UnsupportedFormat));
    };
    if is_animated(format.decoder())? {
        return Ok(Err(UnsupportedImageReason::AnimatedImage));
    }
    Ok(Ok(format))
}

/// Compresses a source read in the turn that `entry` holds.
pub(crate) fn compress_standalone_image(
    entry: DecodeEntry<'static>,
    request: StandaloneImageRequest<'_>,
) -> StandaloneImageResult {
    compress(entry, request).unwrap_or_else(|error| {
        if is_image_too_large(&error) {
            StandaloneImageResult::TooLarge
        } else {
            StandaloneImageResult::Failed
        }
    })
}

fn compress(
    entry: DecodeEntry<'static>,
    request: StandaloneImageRequest<'_>,
) -> Result<StandaloneImageResult> {
    let Some(profile) = resolve_standalone_profile(request.preset, request.jpeg_quality) else {
        anyhow::bail!("Original is not a standalone batch compression preset");
    };
    let is_animated = |format| is_animated_image(request.source_bytes, format);
    let source_format = match admit_image(request.source_bytes, is_animated)? {
        Ok(format) => format,
        Err(reason) => return Ok(StandaloneImageResult::Unsupported { reason }),
    };

    with_source_image_bytes(
        entry,
        request.source_bytes,
        source_format.decoder(),
        |width, height| Some(profile.target_dimensions(width, height)),
        |image, descriptor| compress_decoded(&request, profile, source_format, image, &descriptor),
    )
}

/// Encodes a decoded source, unless the bytes it came from are already as good.
fn compress_decoded(
    request: &StandaloneImageRequest<'_>,
    profile: ResolvedStandaloneProfile,
    source_format: RasterFileFormat,
    image: DynamicImage,
    source: &SourceImageDescriptor,
) -> Result<StandaloneImageResult> {
    let output_format = output_format(source_format, request.output_mode);
    let original_dimensions = (source.width, source.height);
    let output_dimensions = profile.target_dimensions(source.width, source.height);
    let color_profile = source.color_profile.as_ref();
    let raster = prepare_raster(image, output_format, request.jpeg_background, color_profile)
        .resize(Some(output_dimensions))?;
    let bytes = encode_output(&raster, output_format, profile.jpeg_quality, color_profile)?;

    if output_format == source_format
        && should_keep_original(request.source_bytes.len(), bytes.len())
    {
        return Ok(StandaloneImageResult::AlreadyOptimized(
            StandaloneImageOutput {
                bytes: request.source_bytes.to_vec(),
                format: source_format,
                original_dimensions,
                output_dimensions: original_dimensions,
            },
        ));
    }

    Ok(StandaloneImageResult::Compressed(StandaloneImageOutput {
        bytes,
        format: output_format,
        original_dimensions,
        output_dimensions,
    }))
}

/// The format a source comes out in: the one decision behind output names and settings.
pub(crate) fn output_format(
    source: RasterFileFormat,
    mode: StandaloneImageOutputMode,
) -> RasterFileFormat {
    match mode {
        StandaloneImageOutputMode::ConvertToJpeg => RasterFileFormat::Jpeg,
        StandaloneImageOutputMode::KeepSourceFormat => source,
    }
}

/// Gives the pixels the layout of the output. They stay in the profile of the source.
fn prepare_raster(
    image: DynamicImage,
    output_format: RasterFileFormat,
    jpeg_background: [u8; 3],
    color_profile: Option<&ColorProfile>,
) -> Raster {
    match output_format {
        RasterFileFormat::Jpeg if image.color().has_alpha() => {
            // The background is picked in sRGB: other pixels need it in their own profile.
            let background = color_profile
                .and_then(|profile| profile.express_srgb(jpeg_background))
                .unwrap_or(jpeg_background);
            Raster::from_rgb_image(flatten_to_rgb(image, background))
        }
        RasterFileFormat::Bmp => Raster::from_rgb_image(image.into_rgb8()),
        // A WebP is never gray, and only a WebP source becomes one.
        RasterFileFormat::Jpeg | RasterFileFormat::Png | RasterFileFormat::WebP => {
            Raster::from_image(image)
        }
    }
}

fn encode_output(
    raster: &Raster,
    format: RasterFileFormat,
    quality: u8,
    color_profile: Option<&ColorProfile>,
) -> Result<Vec<u8>> {
    match format {
        RasterFileFormat::Jpeg => encode_jpeg_file(raster, quality, color_profile),
        RasterFileFormat::Png => encode_png(raster, color_profile),
        RasterFileFormat::WebP => {
            encode_webp(raster, output_quality(format, quality), color_profile)
        }
        // A BMP source comes without a profile, and only such a source becomes a BMP.
        RasterFileFormat::Bmp => encode_bmp(raster),
    }
}

fn output_quality(format: RasterFileFormat, jpeg_quality: u8) -> u8 {
    match format {
        RasterFileFormat::WebP => AUTOMATIC_LOSSY_QUALITY,
        RasterFileFormat::Jpeg | RasterFileFormat::Png | RasterFileFormat::Bmp => jpeg_quality,
    }
}

#[cfg(test)]
mod tests;
