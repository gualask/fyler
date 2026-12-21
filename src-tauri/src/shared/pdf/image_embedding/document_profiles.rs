use std::collections::HashMap;

use lopdf::{Document as PdfDoc, Object, ObjectId, Stream, dictionary};

use super::xobject::ImageColorSpace;
use crate::shared::raster_compression::ColorProfile;

/// The color profiles a document holds: the images that share one refer to the same object.
#[derive(Default)]
pub(crate) struct DocumentProfiles(HashMap<ColorProfile, ObjectId>);

impl DocumentProfiles {
    /// The color space of samples a profile describes, laid out like those of `device`.
    pub(super) fn color_space(
        &mut self,
        doc: &mut PdfDoc,
        profile: ColorProfile,
        device: ImageColorSpace,
    ) -> Object {
        let id = *self.0.entry(profile).or_insert_with_key(|profile| {
            doc.add_object(Stream::new(
                dictionary! {
                    "N" => device.components(),
                    "Alternate" => device.name(),
                },
                profile.icc().to_vec(),
            ))
        });
        Object::Array(vec!["ICCBased".into(), id.into()])
    }
}
