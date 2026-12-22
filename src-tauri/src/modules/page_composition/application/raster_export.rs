use image::RgbImage;

use crate::shared::raster_compression::{
    AUTOMATIC_LOSSY_QUALITY, JpegColor, ProfiledSamples, Raster, RasterColor, encode_jpeg,
    flatten_to_white_rgb, prepare_ahead, resolve_page_profile, validate_raster_layout,
    with_source_image,
};

use crate::shared::pdf::image_embedding::QuarterTurn;

use super::contracts::{CompositionPreviewLayout, ImageOptimizationOptions, Rect};

const DEFAULT_COMPOSITION_DPI: u16 = 220;

fn canvas_dimensions(page: Rect, dpi: u16) -> anyhow::Result<(u32, u32)> {
    let scale = f64::from(dpi) / 72.0;
    let width = (page.width_pt * scale).round() as u32;
    let height = (page.height_pt * scale).round() as u32;
    validate_raster_layout(width, height, RasterColor::Rgb)?;
    anyhow::ensure!(
        width <= u32::from(u16::MAX) && height <= u32::from(u16::MAX),
        "JPEG canvas exceeds encoder dimensions"
    );
    Ok((width, height))
}

fn raster_rect(page: Rect, draw: Rect, dpi: u16) -> anyhow::Result<(u32, u32, u32, u32)> {
    let scale = f64::from(dpi) / 72.0;
    let left = (draw.x_pt * scale).round() as i64;
    let right = ((draw.x_pt + draw.width_pt) * scale).round() as i64;
    let top = ((page.height_pt - draw.y_pt - draw.height_pt) * scale).round() as i64;
    let bottom = ((page.height_pt - draw.y_pt) * scale).round() as i64;
    anyhow::ensure!(
        left >= 0 && top >= 0 && right > left && bottom > top,
        "invalid raster draw rectangle"
    );
    Ok((
        left as u32,
        top as u32,
        (right - left) as u32,
        (bottom - top) as u32,
    ))
}

/// An image and its place on the canvas, in pixels.
struct PlacedImage<'a> {
    path: &'a str,
    rotation: QuarterTurn,
    position: (u32, u32),
    size: (u32, u32),
}

impl<'a> PlacedImage<'a> {
    fn new(
        path: &'a str,
        rotation: QuarterTurn,
        page: Rect,
        draw: Rect,
        dpi: u16,
    ) -> anyhow::Result<Self> {
        let (x, y, width, height) = raster_rect(page, draw, dpi)?;
        Ok(Self {
            path,
            rotation,
            position: (x, y),
            size: (width, height),
        })
    }
}

/// Draws an image at the size it has on the canvas, in sRGB: the two images can come with
/// different profiles.
fn draw_image(image: &PlacedImage<'_>) -> anyhow::Result<RgbImage> {
    let (width, height) = image.size;
    with_source_image(
        image.path,
        |_, _| Some(image.rotation.rotated_dimensions(width, height)),
        |source, descriptor| {
            let source = flatten_to_white_rgb(image.rotation.rotate_image(source));
            let drawn = Raster::from_rgb_image(source).scale(image.size)?;
            let to_srgb = descriptor
                .color_profile
                .and_then(|profile| profile.to_srgb(ProfiledSamples::Rgb));
            let pixels = match to_srgb {
                Some(to_srgb) => to_srgb.apply(drawn.data())?,
                None => drawn.into_data(),
            };
            RgbImage::from_raw(width, height, pixels).context("create drawn image")
        },
    )
}

fn place_images(canvas: &mut RgbImage, images: &[PlacedImage<'_>]) -> anyhow::Result<()> {
    for PlacedImage { position, size, .. } in images {
        anyhow::ensure!(
            position.0.saturating_add(size.0) <= canvas.width()
                && position.1.saturating_add(size.1) <= canvas.height(),
            "image placement exceeds JPEG canvas"
        );
    }
    prepare_ahead(images, draw_image, |drawn| {
        for (image, drawn) in images.iter().zip(drawn) {
            let (x, y) = image.position;
            image::imageops::replace(canvas, &drawn?, i64::from(x), i64::from(y));
        }
        Ok(())
    })
}

pub(super) fn compose_jpeg(
    layout: &CompositionPreviewLayout,
    top_path: &str,
    top_rotation: QuarterTurn,
    bottom_path: &str,
    bottom_rotation: QuarterTurn,
    optimization: ImageOptimizationOptions,
) -> anyhow::Result<Vec<u8>> {
    let profile = resolve_page_profile(optimization.preset, optimization.jpeg_quality);
    let dpi = profile.target_dpi.unwrap_or(DEFAULT_COMPOSITION_DPI);
    let quality = profile.jpeg_quality.unwrap_or(AUTOMATIC_LOSSY_QUALITY);
    let page = layout.page_rect;
    let (width, height) = canvas_dimensions(page, dpi)?;

    let top_draw = layout
        .regions
        .top
        .draw_rect
        .context("missing front draw rectangle")?;
    let bottom_draw = layout
        .regions
        .bottom
        .draw_rect
        .context("missing back draw rectangle")?;
    let images = [
        PlacedImage::new(top_path, top_rotation, page, top_draw, dpi)?,
        PlacedImage::new(bottom_path, bottom_rotation, page, bottom_draw, dpi)?,
    ];
    let mut canvas = RgbImage::from_pixel(width, height, image::Rgb([255, 255, 255]));
    place_images(&mut canvas, &images)?;

    encode_jpeg(canvas.as_raw(), width, height, JpegColor::Rgb, quality)
}

use anyhow::Context as _;

#[cfg(test)]
mod tests {
    use image::RgbImage;

    use super::{PlacedImage, canvas_dimensions, draw_image, place_images, raster_rect};
    use crate::modules::page_composition::application::contracts::Rect;
    use crate::shared::pdf::image_embedding::QuarterTurn;
    use crate::shared::raster_compression::{ColorProfile, Raster, RasterColor, encode_jpeg_file};

    #[test]
    fn portrait_a4_uses_the_requested_dpi() -> anyhow::Result<()> {
        let page = Rect {
            x_pt: 0.0,
            y_pt: 0.0,
            width_pt: 210.0 * 72.0 / 25.4,
            height_pt: 297.0 * 72.0 / 25.4,
        };
        assert_eq!(canvas_dimensions(page, 220)?, (1819, 2572));
        Ok(())
    }

    #[test]
    fn pdf_bottom_left_rect_maps_to_raster_top_left_coordinates() -> anyhow::Result<()> {
        let page = Rect {
            x_pt: 0.0,
            y_pt: 0.0,
            width_pt: 600.0,
            height_pt: 800.0,
        };
        let draw = Rect {
            x_pt: 100.0,
            y_pt: 500.0,
            width_pt: 200.0,
            height_pt: 100.0,
        };
        assert_eq!(raster_rect(page, draw, 72)?, (100, 200, 200, 100));
        Ok(())
    }

    #[test]
    fn an_image_is_drawn_with_the_look_its_profile_describes() -> anyhow::Result<()> {
        let red = [200, 60, 30];
        let folder = tempfile::tempdir()?;
        let mut drawn = Vec::new();
        for (name, profile) in [
            ("untagged.jpg", None),
            ("phone.jpg", Some(ColorProfile::display_p3())),
        ] {
            let path = folder.path().join(name);
            let picture = Raster::new(64, 64, RasterColor::Rgb, red.repeat(64 * 64));
            let jpeg = encode_jpeg_file(&picture, 95, profile.as_ref())?;
            std::fs::write(&path, jpeg)?;
            let image = draw_image(&PlacedImage {
                path: path.to_string_lossy().as_ref(),
                rotation: QuarterTurn::Identity,
                position: (0, 0),
                size: (32, 32),
            })?;
            drawn.push(image.get_pixel(16, 16).0);
        }

        assert!((0..3).all(|channel| drawn[0][channel].abs_diff(red[channel]) <= 3));
        // The same red takes a higher value in sRGB, whose strongest red is weaker.
        assert!(drawn[1][0] > drawn[0][0] + 10, "{drawn:?}");
        Ok(())
    }

    #[test]
    fn images_fill_their_places_turned_whether_reduced_or_enlarged() -> anyhow::Result<()> {
        const LEFT: [u8; 3] = [200, 40, 40];
        const RIGHT: [u8; 3] = [40, 40, 200];
        const PAPER: [u8; 3] = [255, 255, 255];
        let folder = tempfile::tempdir()?;
        let path = |name: &str| folder.path().join(name).to_string_lossy().into_owned();
        for (name, scale) in [("large.jpg", 40), ("small.png", 2)] {
            RgbImage::from_fn(8 * scale, 4 * scale, |x, _| {
                image::Rgb(if x < 4 * scale { LEFT } else { RIGHT })
            })
            .save(path(name))?;
        }
        let (large, small) = (path("large.jpg"), path("small.png"));
        let mut canvas = RgbImage::from_pixel(100, 200, image::Rgb(PAPER));

        place_images(
            &mut canvas,
            &[
                PlacedImage {
                    path: &large,
                    rotation: QuarterTurn::Clockwise90,
                    position: (10, 10),
                    size: (40, 80),
                },
                PlacedImage {
                    path: &small,
                    rotation: QuarterTurn::Identity,
                    position: (10, 110),
                    size: (80, 40),
                },
            ],
        )?;

        // A clockwise turn brings the left side to the top.
        for (x, y, expected) in [
            (30, 20, LEFT),
            (30, 80, RIGHT),
            (70, 50, PAPER),
            (20, 130, LEFT),
            (80, 130, RIGHT),
            (50, 160, PAPER),
        ] {
            let pixel = canvas.get_pixel(x, y).0;
            assert!(
                (0..3).all(|channel| pixel[channel].abs_diff(expected[channel]) <= 6),
                "({x}, {y}): {pixel:?} instead of {expected:?}"
            );
        }
        let outside = PlacedImage {
            path: &small,
            rotation: QuarterTurn::Identity,
            position: (30, 0),
            size: (80, 40),
        };
        assert!(place_images(&mut canvas, &[outside]).is_err());
        Ok(())
    }
}
