use anyhow::{Context, Result};
use image::DynamicImage;

use crate::shared::raster_compression::{
    ColorProfile, JpegColor, PngRows, Raster, encode_jpeg, flatten_to_white,
};

use super::policy::{ImageEmbedDecision, PdfImageEncoding};
use super::xobject::{EmbeddedImageXObject, ImageColorSpace, ImageData};

/// Encodes a decoded image according to the provided embedding decision.
///
/// `color_profile` describes its pixels. A gray image stays gray.
pub(super) fn prepare_pdf_image(
    img: DynamicImage,
    decision: ImageEmbedDecision,
    resize_to: Option<(u32, u32)>,
    color_profile: Option<ColorProfile>,
) -> Result<EmbeddedImageXObject> {
    let opaque = if decision.flatten_alpha {
        flatten_to_white(img)
    } else {
        img
    };
    let raster = Raster::from_image(opaque).resize(resize_to)?;

    Ok(EmbeddedImageXObject {
        width_px: raster.width(),
        height_px: raster.height(),
        color_space: ImageColorSpace::of(raster.color())
            .context("a PDF has no color space for the image")?,
        color_profile,
        data: match decision.encoding {
            PdfImageEncoding::Lossless => encode_lossless(raster)?,
            PdfImageEncoding::Jpeg { quality } => ImageData::Jpeg(encode_jpeg(
                raster.data(),
                raster.width(),
                raster.height(),
                JpegColor::of(raster.color()).context("a JPEG cannot hold the image")?,
                quality,
            )?),
        },
    })
}

/// Encodes every sample exactly, as PNG rows when their filters make the image smaller.
///
/// Otherwise the samples get the stronger compression of the document, which on the flat graphics
/// that end up here takes little time.
fn encode_lossless(raster: Raster) -> Result<ImageData> {
    Ok(match PngRows::encode_if_smaller(&raster)? {
        Some(rows) => ImageData::PngRows(rows.deflated),
        None => ImageData::Samples(raster.into_data()),
    })
}

#[cfg(test)]
mod tests {
    use super::super::policy::{ImageEmbedDecision, PdfImageEncoding};
    use super::super::xobject::ImageData;
    use super::prepare_pdf_image;
    use image::{DynamicImage, RgbImage, RgbaImage};

    #[test]
    fn jpeg_encoding_gives_a_jpeg() -> anyhow::Result<()> {
        let img =
            DynamicImage::ImageRgb8(RgbImage::from_pixel(1600, 900, image::Rgb([120, 140, 160])));
        let prepared = prepare_pdf_image(
            img,
            ImageEmbedDecision {
                flatten_alpha: false,
                encoding: PdfImageEncoding::Jpeg { quality: 82 },
            },
            None,
            None,
        )?;

        let ImageData::Jpeg(jpeg) = prepared.data else {
            anyhow::bail!("expected a JPEG");
        };
        assert!(jpeg.len() < (1600 * 900 * 3) / 10);
        Ok(())
    }

    #[test]
    fn flatten_alpha_outputs_rgb_dimensions() -> anyhow::Result<()> {
        let img = DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            640,
            360,
            image::Rgba([0, 64, 255, 128]),
        ));
        let prepared = prepare_pdf_image(
            img,
            ImageEmbedDecision {
                flatten_alpha: true,
                encoding: PdfImageEncoding::Jpeg { quality: 82 },
            },
            None,
            None,
        )?;

        assert_eq!((prepared.width_px, prepared.height_px), (640, 360));
        assert!(matches!(prepared.data, ImageData::Jpeg(_)));
        Ok(())
    }
}
