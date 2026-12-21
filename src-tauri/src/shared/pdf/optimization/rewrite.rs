use anyhow::Result;
use lopdf::{Object, Stream};

use crate::shared::raster_compression::{JpegColor, Raster, RasterColor, encode_jpeg};

use super::plan::OutputEncoding;

fn jpeg_color(color: RasterColor) -> JpegColor {
    match color {
        RasterColor::Gray => JpegColor::Luma,
        RasterColor::Rgb => JpegColor::Rgb,
        RasterColor::Rgba => unreachable!("PDF optimization does not produce RGBA rasters"),
        RasterColor::Cmyk => JpegColor::Cmyk,
    }
}

/// Encodes a raster so that a PDF reader gets its samples back.
///
/// A PDF reads the CMYK samples of a JPEG as they are stored, while `encode_jpeg` stores them
/// inverted, as JPEG files do: inverting them first cancels that out.
fn encode_raster_as_jpeg(raster: &mut Raster, quality: u8) -> Result<Vec<u8>> {
    if raster.color() == RasterColor::Cmyk {
        raster.invert();
    }
    encode_jpeg(
        raster.data(),
        raster.width(),
        raster.height(),
        jpeg_color(raster.color()),
        quality,
    )
}

/// Describes the new samples. The color space stays, with its profile if it has one: the samples keep
/// their meaning.
fn normalize_common_dict(stream: &mut Stream, raster: &Raster) {
    stream.dict.set("Width", raster.width() as i64);
    stream.dict.set("Height", raster.height() as i64);
    stream.dict.set("BitsPerComponent", 8);
    stream.dict.remove(b"DecodeParms");
}

fn rewrite_raw(stream: &mut Stream, raster: Raster) {
    stream.dict.remove(b"Filter");
    normalize_common_dict(stream, &raster);
    stream.set_plain_content(raster.into_data());
}

fn rewrite_jpeg(stream: &mut Stream, mut raster: Raster, quality: u8) -> Result<()> {
    let jpeg = encode_raster_as_jpeg(&mut raster, quality)?;

    stream.dict.remove(b"Filter");
    stream.set_content(jpeg);
    stream
        .dict
        .set("Filter", Object::Name(b"DCTDecode".to_vec()));
    normalize_common_dict(stream, &raster);
    Ok(())
}

/// Rewrites a PDF image stream using the provided decoded raster and output encoding.
///
/// Returns the rewritten stream size in bytes.
pub fn rewrite_stream(
    stream: &mut Stream,
    raster: Raster,
    encoding: OutputEncoding,
) -> Result<usize> {
    match encoding {
        OutputEncoding::Raw => {
            rewrite_raw(stream, raster);
            Ok(stream.content.len())
        }
        OutputEncoding::Jpeg(quality) => {
            rewrite_jpeg(stream, raster, quality)?;
            Ok(stream.content.len())
        }
    }
}
