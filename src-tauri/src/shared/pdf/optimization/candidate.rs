use lopdf::{Document as PdfDoc, Object, ObjectId, Stream};

use crate::shared::pdf::image_xobject::{is_image, is_imported_image};
use crate::shared::raster_compression::{JpegSource, RasterColor, validate_raster_layout};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// How the samples of an image are laid out, whether or not a profile says what they look like.
pub enum SupportedColorSpace {
    Gray,
    Rgb,
    Cmyk,
}

impl SupportedColorSpace {
    /// The color of the raster its samples decode to.
    pub fn raster_color(self) -> RasterColor {
        match self {
            Self::Gray => RasterColor::Gray,
            Self::Rgb => RasterColor::Rgb,
            Self::Cmyk => RasterColor::Cmyk,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Source encoding detected from PDF stream filters.
pub enum SourceEncoding {
    Raw,
    Jpeg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Reasons why an image candidate is not optimized.
pub enum CandidateSkipReason {
    /// Not supported by the optimizer (format/filters/colorspace/etc).
    Unsupported,
    /// Potentially unsafe to optimize (e.g. masks, missing metadata).
    Risky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// A PDF XObject image stream that is eligible (or nearly eligible) for optimization.
pub struct ImageCandidate {
    pub object_id: ObjectId,
    pub width: u32,
    pub height: u32,
    pub color_space: SupportedColorSpace,
    pub source_encoding: SourceEncoding,
    pub original_size: usize,
    pub soft_mask: Option<SoftMask>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// The image that says how opaque each pixel of a candidate is, as large as the candidate.
pub struct SoftMask {
    pub object_id: ObjectId,
    pub source_encoding: SourceEncoding,
}

fn dict_u32(obj: &Object, key: &[u8]) -> u32 {
    obj.as_stream()
        .ok()
        .and_then(|stream| stream.dict.get(key).ok())
        .and_then(|value| value.as_i64().ok())
        .unwrap_or(0) as u32
}

/// Reads the soft mask of an image, if it has one.
///
/// A mask of another kind is risky, and so is a soft mask that says more than how opaque each pixel
/// is: with a `Matte` it is part of the colors, which must stay exact.
fn soft_mask(
    doc: &PdfDoc,
    image: &Stream,
    dimensions: (u32, u32),
) -> Result<Option<SoftMask>, CandidateSkipReason> {
    if image.dict.has(b"Mask") {
        return Err(CandidateSkipReason::Risky);
    }
    let Ok(entry) = image.dict.get(b"SMask") else {
        return Ok(None);
    };
    let Ok((Some(object_id), object @ Object::Stream(mask))) = doc.dereference(entry) else {
        return Err(CandidateSkipReason::Risky);
    };
    let opacity_only = !mask.dict.has(b"Matte")
        && !mask.dict.has(b"Decode")
        && bits_per_component(mask) == 8
        && (dict_u32(object, b"Width"), dict_u32(object, b"Height")) == dimensions
        && image_color_space(doc, object) == Ok(SupportedColorSpace::Gray);
    if !opacity_only {
        return Err(CandidateSkipReason::Risky);
    }
    Ok(Some(SoftMask {
        object_id,
        source_encoding: source_encoding(doc, object)?,
    }))
}

fn bits_per_component(image: &Stream) -> i64 {
    image
        .dict
        .get(b"BitsPerComponent")
        .ok()
        .and_then(|value| value.as_i64().ok())
        .unwrap_or(8)
}

fn device_color_space(name: &[u8]) -> Result<SupportedColorSpace, CandidateSkipReason> {
    match name {
        b"DeviceRGB" => Ok(SupportedColorSpace::Rgb),
        b"DeviceGray" => Ok(SupportedColorSpace::Gray),
        b"DeviceCMYK" => Ok(SupportedColorSpace::Cmyk),
        _ => Err(CandidateSkipReason::Unsupported),
    }
}

/// Tells which device color the samples of an ICC profile are laid out like.
///
/// A range of its own marks samples that are not amounts of light or ink, such as Lab: a JPEG would
/// mix their lightness with their color.
fn icc_color_space(
    doc: &PdfDoc,
    parameters: &[Object],
) -> Result<SupportedColorSpace, CandidateSkipReason> {
    let profile = parameters
        .first()
        .and_then(|profile| doc.dereference(profile).ok())
        .and_then(|(_, profile)| profile.as_stream().ok())
        .ok_or(CandidateSkipReason::Risky)?;
    if let Ok(range) = profile.dict.get_deref(b"Range", doc)
        && !is_unit_range(range)
    {
        return Err(CandidateSkipReason::Unsupported);
    }
    match profile.dict.get_deref(b"N", doc).and_then(Object::as_i64) {
        Ok(1) => Ok(SupportedColorSpace::Gray),
        Ok(3) => Ok(SupportedColorSpace::Rgb),
        Ok(4) => Ok(SupportedColorSpace::Cmyk),
        _ => Err(CandidateSkipReason::Risky),
    }
}

/// Whether every component goes from 0 to 1, as it does when a profile gives no range.
fn is_unit_range(range: &Object) -> bool {
    range.as_array().is_ok_and(|limits| {
        limits.iter().enumerate().all(|(index, limit)| {
            let expected = if index % 2 == 0 { 0.0 } else { 1.0 };
            limit.as_float().is_ok_and(|limit| limit == expected)
        })
    })
}

fn image_color_space(
    doc: &PdfDoc,
    obj: &Object,
) -> Result<SupportedColorSpace, CandidateSkipReason> {
    let stream = obj
        .as_stream()
        .map_err(|_| CandidateSkipReason::Unsupported)?;
    let color_space = stream
        .dict
        .get_deref(b"ColorSpace", doc)
        .map_err(|_| CandidateSkipReason::Risky)?;
    match color_space {
        Object::Name(name) => device_color_space(name),
        Object::Array(items) => match items.split_first() {
            Some((Object::Name(name), parameters)) if name == b"ICCBased" => {
                icc_color_space(doc, parameters)
            }
            Some((Object::Name(name), _)) => device_color_space(name),
            _ => Err(CandidateSkipReason::Risky),
        },
        _ => Err(CandidateSkipReason::Risky),
    }
}

/// Reads how the PDF says that the colors of a JPEG are stored, when it does.
fn declared_color_differences(doc: &PdfDoc, image: &Stream) -> Option<bool> {
    let parameters = match image.dict.get_deref(b"DecodeParms", doc).ok()? {
        Object::Array(filters) => doc.dereference(filters.first()?).ok()?.1,
        parameters => parameters,
    };
    let transform = parameters
        .as_dict()
        .ok()?
        .get_deref(b"ColorTransform", doc)
        .ok()?;
    Some(transform.as_i64().ok()? != 0)
}

/// Whether the PDF says nothing about the colors of a JPEG that its decoder would not know.
///
/// The decoder reads the JPEG alone. Where the PDF says something else, it would take the colors
/// for others, and the rewritten image would keep them.
fn jpeg_colors_are_certain(doc: &PdfDoc, image: &Stream) -> bool {
    let Some(declared) = declared_color_differences(doc, image) else {
        return true;
    };
    JpegSource::read(&image.content).is_ok_and(|jpeg| {
        jpeg.stores_color_differences()
            .is_none_or(|stored| stored == declared)
    })
}

fn source_encoding(doc: &PdfDoc, obj: &Object) -> Result<SourceEncoding, CandidateSkipReason> {
    let stream = obj
        .as_stream()
        .map_err(|_| CandidateSkipReason::Unsupported)?;
    let Ok(filters) = stream.filters() else {
        return Ok(SourceEncoding::Raw);
    };

    match filters.as_slice() {
        [] => Ok(SourceEncoding::Raw),
        [b"FlateDecode"] | [b"LZWDecode"] | [b"ASCII85Decode"] => Ok(SourceEncoding::Raw),
        [b"DCTDecode"] if jpeg_colors_are_certain(doc, stream) => Ok(SourceEncoding::Jpeg),
        [b"DCTDecode"] => Err(CandidateSkipReason::Risky),
        _ => Err(CandidateSkipReason::Unsupported),
    }
}

/// Attempts to classify an object as an optimizable image candidate.
///
/// Returns:
/// - `None` when the object is not an image XObject
/// - `Some(Ok(candidate))` when it is an eligible candidate
/// - `Some(Err(reason))` when it is an image but should be skipped
pub fn discover_candidate(
    doc: &PdfDoc,
    object_id: ObjectId,
    obj: &Object,
    skip_fyler_imported: bool,
) -> Option<Result<ImageCandidate, CandidateSkipReason>> {
    let stream = obj.as_stream().ok()?;
    if !is_image(stream) {
        return None;
    }

    if skip_fyler_imported && is_imported_image(stream) {
        return Some(Err(CandidateSkipReason::Unsupported));
    }

    if bits_per_component(stream) != 8 {
        return Some(Err(CandidateSkipReason::Unsupported));
    }

    let width = dict_u32(obj, b"Width");
    let height = dict_u32(obj, b"Height");
    if width == 0 || height == 0 {
        return Some(Err(CandidateSkipReason::Risky));
    }

    let soft_mask = match soft_mask(doc, stream, (width, height)) {
        Ok(soft_mask) => soft_mask,
        Err(reason) => return Some(Err(reason)),
    };

    Some(image_color_space(doc, obj).and_then(|color_space| {
        validate_raster_layout(width, height, color_space.raster_color())
            .map_err(|_| CandidateSkipReason::Risky)?;
        source_encoding(doc, obj).map(|encoding| ImageCandidate {
            object_id,
            width,
            height,
            color_space,
            source_encoding: encoding,
            original_size: stream.content.len(),
            soft_mask,
        })
    }))
}
