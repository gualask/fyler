//! Images whose samples say how opaque something else is, rather than show a picture.

use std::collections::HashSet;

use lopdf::{Dictionary, Document as PdfDoc, Object, ObjectId};

use super::analysis::images_drawn_by_form;

/// Finds the images that a document uses as masks.
///
/// Another image names one as its mask, or a graphics state names a group that draws them.
pub(super) fn find_mask_images(doc: &PdfDoc) -> HashSet<ObjectId> {
    let mut masks = Masks {
        doc,
        images: HashSet::new(),
        groups: HashSet::new(),
    };
    for object in doc.objects.values() {
        masks.collect(object);
    }
    masks.images
}

struct Masks<'a> {
    doc: &'a PdfDoc,
    images: HashSet<ObjectId>,
    /// The groups already looked into, which many graphics states can share.
    groups: HashSet<ObjectId>,
}

impl Masks<'_> {
    /// Looks for masks in an object and in those written inside it.
    fn collect(&mut self, object: &Object) {
        match object {
            Object::Array(items) => items.iter().for_each(|item| self.collect(item)),
            Object::Dictionary(dictionary) => self.collect_entries(dictionary),
            Object::Stream(stream) => self.collect_entries(&stream.dict),
            _ => {}
        }
    }

    fn collect_entries(&mut self, dictionary: &Dictionary) {
        for (key, value) in dictionary {
            if matches!(key.as_slice(), b"SMask" | b"Mask") {
                self.add(value);
            } else {
                self.collect(value);
            }
        }
    }

    fn add(&mut self, mask: &Object) {
        match self.doc.dereference(mask) {
            Ok((Some(image), Object::Stream(_))) => {
                self.images.insert(image);
            }
            Ok((_, Object::Dictionary(soft_mask))) => {
                if let Ok(group) = soft_mask.get(b"G").and_then(Object::as_reference)
                    && self.groups.insert(group)
                {
                    self.images.extend(images_drawn_by_form(self.doc, group));
                }
            }
            _ => {}
        }
    }
}
