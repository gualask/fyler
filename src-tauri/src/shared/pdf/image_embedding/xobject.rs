use lopdf::{Document as PdfDoc, Object, ObjectId, Stream, dictionary};

use super::document_profiles::DocumentProfiles;
use crate::shared::raster_compression::{ColorProfile, PngRows, RasterColor};

/// The color spaces an embedded image can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ImageColorSpace {
    Gray,
    Rgb,
}

impl ImageColorSpace {
    /// The color space that shows a raster as it is, when there is one.
    pub(super) fn of(color: RasterColor) -> Option<Self> {
        match color {
            RasterColor::Gray => Some(Self::Gray),
            RasterColor::Rgb => Some(Self::Rgb),
            RasterColor::Rgba | RasterColor::Cmyk => None,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Gray => "DeviceGray",
            Self::Rgb => "DeviceRGB",
        }
    }

    pub(super) fn components(self) -> i64 {
        let color = match self {
            Self::Gray => RasterColor::Gray,
            Self::Rgb => RasterColor::Rgb,
        };
        color.components() as i64
    }
}

/// The eight-bit samples of an embedded image, encoded in one of the ways a PDF can read.
#[derive(Debug)]
pub(super) enum ImageData {
    Jpeg(Vec<u8>),
    /// The deflated rows of a PNG.
    PngRows(Vec<u8>),
    /// Samples that are deflated when they enter the document.
    Samples(Vec<u8>),
}

/// An image ready to become an object of a PDF.
pub(super) struct EmbeddedImageXObject {
    pub(super) width_px: u32,
    pub(super) height_px: u32,
    pub(super) color_space: ImageColorSpace,
    pub(super) color_profile: Option<ColorProfile>,
    pub(super) data: ImageData,
}

/// An image whose data is final. Only its profile still has to find its place in a document.
pub(super) struct PreparedImage {
    stream: Stream,
    color_space: ImageColorSpace,
    color_profile: Option<ColorProfile>,
}

impl PreparedImage {
    pub(super) fn add_to(self, doc: &mut PdfDoc, profiles: &mut DocumentProfiles) -> ObjectId {
        let mut stream = self.stream;
        if let Some(profile) = self.color_profile {
            let color_space = profiles.color_space(doc, profile, self.color_space);
            stream.dict.set("ColorSpace", color_space);
        }
        doc.add_object(stream)
    }
}

impl EmbeddedImageXObject {
    pub(super) fn from_png_rows(rows: PngRows, profile: Option<ColorProfile>) -> Option<Self> {
        Some(Self {
            width_px: rows.width,
            height_px: rows.height,
            color_space: ImageColorSpace::of(rows.color)?,
            color_profile: profile,
            data: ImageData::PngRows(rows.deflated),
        })
    }

    /// Finishes the data of the image, which can take long.
    pub(super) fn prepare(self) -> lopdf::Result<PreparedImage> {
        Ok(PreparedImage {
            color_space: self.color_space,
            color_profile: self.color_profile.clone(),
            stream: self.into_stream()?,
        })
    }

    fn into_stream(self) -> lopdf::Result<Stream> {
        let mut dictionary = dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            // Marker used by the PDF optimizer to skip re-processing imported image pages.
            "FylerImportedImage" => Object::Boolean(true),
            "Width" => i64::from(self.width_px),
            "Height" => i64::from(self.height_px),
            "ColorSpace" => self.color_space.name(),
            "BitsPerComponent" => 8,
        };
        match self.data {
            ImageData::Jpeg(jpeg) => {
                dictionary.set("Filter", "DCTDecode");
                Ok(Stream::new(dictionary, jpeg))
            }
            ImageData::PngRows(rows) => {
                dictionary.set("Filter", "FlateDecode");
                dictionary.set(
                    "DecodeParms",
                    dictionary! {
                        // Any PNG filter: each row names its own.
                        "Predictor" => 15,
                        "Colors" => self.color_space.components(),
                        "BitsPerComponent" => 8,
                        "Columns" => i64::from(self.width_px),
                    },
                );
                Ok(Stream::new(dictionary, rows))
            }
            ImageData::Samples(samples) => {
                // Now rather than at the save, so that the document does not hold raw pixels.
                let mut stream = Stream::new(dictionary, samples);
                stream.compress()?;
                Ok(stream)
            }
        }
    }
}
