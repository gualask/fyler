//! How an image of a PDF is told from its other objects.

use lopdf::{Object, Stream};

/// Marks the images Fyler embedded itself, which an export has already compressed as asked.
pub(crate) const IMPORTED_IMAGE_KEY: &str = "FylerImportedImage";

pub(crate) fn is_image(stream: &Stream) -> bool {
    stream
        .dict
        .get(b"Subtype")
        .and_then(Object::as_name)
        .is_ok_and(|subtype| subtype == b"Image")
}

pub(crate) fn is_imported_image(stream: &Stream) -> bool {
    stream.dict.has(IMPORTED_IMAGE_KEY.as_bytes())
}
