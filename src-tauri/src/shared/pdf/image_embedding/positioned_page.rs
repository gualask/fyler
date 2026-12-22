use anyhow::{Context, Result};
use lopdf::{Dictionary, Document as PdfDoc, Object, ObjectId};

use super::image_page::prepare_positioned_image;
use super::page_content::{PdfRect, add_page, draw_image};
use super::{DocumentProfiles, ImageEmbeddingOptions, QuarterTurn};
use crate::shared::raster_compression::prepare_ahead;

pub struct PositionedImage<'a> {
    pub path: &'a str,
    pub draw_rect: PdfRect,
    pub clip_rect: Option<PdfRect>,
    pub rotation: QuarterTurn,
    pub options: &'a ImageEmbeddingOptions,
}

fn image_content(name: &str, image: &PositionedImage<'_>, rotation: QuarterTurn) -> String {
    let clip = image.clip_rect.map_or_else(String::new, |clip| {
        format!(
            "{:.4} {:.4} {:.4} {:.4} re W n ",
            clip.x, clip.y, clip.width, clip.height
        )
    });
    let image = draw_image(name, image.draw_rect, rotation);
    format!("q {clip}{image} Q\n")
}

/// Appends one page containing independently positioned image XObjects.
///
/// The caller owns page geometry and workflow semantics. This capability only prepares images,
/// applies optional clipping and rotation, and writes the page resources/content stream.
pub fn append_positioned_images_as_page(
    doc: &mut PdfDoc,
    profiles: &mut DocumentProfiles,
    page_width: f64,
    page_height: f64,
    images: &[PositionedImage<'_>],
) -> Result<ObjectId> {
    anyhow::ensure!(
        page_width > 0.0 && page_height > 0.0,
        "invalid page dimensions"
    );
    anyhow::ensure!(!images.is_empty(), "positioned image page requires content");

    let mut xobjects = Dictionary::new();
    let mut content = format!("1 g 0 0 {page_width:.4} {page_height:.4} re f\n");

    let prepared: Vec<Result<_>> = prepare_ahead(
        images,
        |image| {
            let (xobject, applied_rotation) = prepare_positioned_image(
                image.path,
                image.rotation,
                image.options,
                image.draw_rect.width,
                image.draw_rect.height,
            )?;
            Ok((xobject.prepare()?, applied_rotation))
        },
        |prepared| prepared.collect(),
    );
    for (index, (image, prepared)) in images.iter().zip(prepared).enumerate() {
        let name = format!("Im{index}");
        let (prepared, applied_rotation) =
            prepared.with_context(|| format!("prepare positioned image {index}"))?;
        let image_id = prepared.add_to(doc, profiles);
        xobjects.set(name.as_bytes(), Object::Reference(image_id));
        content.push_str(&image_content(&name, image, applied_rotation));
    }

    let media_box = [0.0, 0.0, page_width, page_height].map(Object::Real);
    Ok(add_page(doc, media_box, xobjects, content))
}

#[cfg(test)]
mod tests {
    use super::prepare_positioned_image;
    use crate::shared::pdf::image_embedding::{ImageEmbeddingOptions, QuarterTurn};

    fn jpeg_with_orientation(width: u32, height: u32, orientation: u16) -> anyhow::Result<Vec<u8>> {
        let mut jpeg = crate::shared::raster_compression::encode_jpeg(
            &vec![96; (width * height * 3) as usize],
            width,
            height,
            crate::shared::raster_compression::JpegColor::Rgb,
            92,
        )?;
        let mut exif = vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0,
        ];
        exif.extend_from_slice(&orientation.to_le_bytes());
        exif.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&exif);
        let segment_len = u16::try_from(app1.len() + 2)?;
        let mut oriented = vec![0xff, 0xd8, 0xff, 0xe1];
        oriented.extend_from_slice(&segment_len.to_be_bytes());
        oriented.extend_from_slice(&app1);
        oriented.extend_from_slice(&jpeg.split_off(2));
        Ok(oriented)
    }

    #[test]
    fn positioned_image_resizes_to_its_drawn_target_dpi() -> anyhow::Result<()> {
        let path = std::env::temp_dir().join(format!(
            "fyler-positioned-image-{}.jpg",
            uuid::Uuid::new_v4()
        ));
        image::RgbImage::from_pixel(1200, 600, image::Rgb([60, 90, 120])).save(&path)?;
        let options = ImageEmbeddingOptions {
            preset: crate::shared::raster_compression::CompressionPreset::Compact,
            jpeg_quality: None,
            target_dpi: Some(120),
        };

        let (image, rotation) = prepare_positioned_image(
            &path.to_string_lossy(),
            QuarterTurn::Identity,
            &options,
            360.0,
            180.0,
        )?;

        assert_eq!((image.width_px, image.height_px), (600, 300));
        assert_eq!(rotation, QuarterTurn::Identity);
        let _ = std::fs::remove_file(path);
        Ok(())
    }

    #[test]
    fn positioned_image_a_little_over_its_target_dpi_keeps_its_pixels() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        let options = ImageEmbeddingOptions {
            preset: crate::shared::raster_compression::CompressionPreset::Light,
            jpeg_quality: None,
            target_dpi: Some(220),
        };
        // Drawn five inches wide.
        for (width, expected) in [(1220, 1220), (1230, 1100)] {
            let path = folder.path().join(format!("{width}.jpg"));
            image::RgbImage::from_pixel(width, width, image::Rgb([60, 90, 120])).save(&path)?;
            let (image, _) = prepare_positioned_image(
                &path.to_string_lossy(),
                QuarterTurn::Identity,
                &options,
                360.0,
                360.0,
            )?;

            assert_eq!((image.width_px, image.height_px), (expected, expected));
        }
        Ok(())
    }

    #[test]
    fn positioned_jpeg_with_exif_orientation_uses_normalized_pixels() -> anyhow::Result<()> {
        let path = std::env::temp_dir().join(format!(
            "fyler-positioned-oriented-image-{}.jpg",
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&path, jpeg_with_orientation(4, 2, 6)?)?;

        let (image, rotation) = prepare_positioned_image(
            &path.to_string_lossy(),
            QuarterTurn::Identity,
            &ImageEmbeddingOptions::original(),
            144.0,
            288.0,
        )?;

        assert_eq!((image.width_px, image.height_px), (2, 4));
        assert_eq!(rotation, QuarterTurn::Identity);
        let _ = std::fs::remove_file(path);
        Ok(())
    }
}
