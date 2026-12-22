//! Encoded images of several pictures, which the `image` crate cannot write.

use std::io::Cursor;

use anyhow::Result;
use image::{Delay, Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};
use tiff::encoder::{TiffEncoder, colortype::RGB8};
use tiff::tags::Tag;

/// The side of every picture made here.
pub(crate) const SIDE: u32 = 8;

fn flat_rgb(color: [u8; 3]) -> Vec<u8> {
    color.repeat((SIDE * SIDE) as usize)
}

fn flat_rgba([red, green, blue]: [u8; 3]) -> RgbaImage {
    RgbaImage::from_pixel(SIDE, SIDE, Rgba([red, green, blue, 255]))
}

/// A GIF that shows one flat color after the other.
pub(crate) fn animated_gif(colors: &[[u8; 3]]) -> Result<Vec<u8>> {
    let mut gif = Vec::new();
    let mut encoder = GifEncoder::new(&mut gif);
    for color in colors {
        let delay = Delay::from_numer_denom_ms(100, 1);
        encoder.encode_frame(Frame::from_parts(flat_rgba(*color), 0, 0, delay))?;
    }
    drop(encoder);
    Ok(gif)
}

/// A PNG that shows one flat color after the other.
pub(crate) fn animated_png(colors: &[[u8; 3]]) -> Result<Vec<u8>> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, SIDE, SIDE);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_animated(u32::try_from(colors.len())?, 0)?;
    let mut writer = encoder.write_header()?;
    for color in colors {
        writer.write_image_data(&flat_rgb(*color))?;
    }
    writer.finish()?;
    Ok(png)
}

/// A lossless WebP that shows one flat color after the other.
pub(crate) fn animated_webp(colors: &[[u8; 3]]) -> Result<Vec<u8>> {
    let failed = |error: webpx::At<webpx::Error>| anyhow::anyhow!("{error}");
    let mut encoder = webpx::AnimationEncoder::new(SIDE, SIDE).map_err(failed)?;
    encoder.set_lossless(true);
    let mut start = 0;
    for color in colors {
        encoder
            .add_frame_rgba(flat_rgba(*color).as_raw(), start)
            .map_err(failed)?;
        start += 100;
    }
    encoder.finish(start).map_err(failed)
}

/// A TIFF with an image for each color, each with the `NewSubfileType` it is given.
pub(crate) fn tiff_of(images: &[([u8; 3], Option<u32>)]) -> Result<Vec<u8>> {
    let mut tiff = Cursor::new(Vec::new());
    let mut encoder = TiffEncoder::new(&mut tiff)?;
    for (color, subfile_type) in images {
        let mut image = encoder.new_image::<RGB8>(SIDE, SIDE)?;
        if let Some(subfile_type) = subfile_type {
            image
                .encoder()
                .write_tag(Tag::NewSubfileType, *subfile_type)?;
        }
        image.write_data(&flat_rgb(*color))?;
    }
    Ok(tiff.into_inner())
}
