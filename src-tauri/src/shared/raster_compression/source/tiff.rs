//! TIFF sources, the one image format that can hold a document of several pages.

use std::io::{BufRead, Seek};

use anyhow::Result;
use image::ImageFormat;
use tiff::decoder::Decoder;
use tiff::tags::Tag;

use super::open_source_reader;

/// The bits of `NewSubfileType` for a smaller copy of another image and for a transparency mask.
const REDUCED_COPY_OR_MASK: u32 = 0b101;
/// The value of the older `SubfileType` for a smaller copy.
const REDUCED_COPY: u32 = 2;

/// Whether a source is a TIFF that holds other pages after the first, the only one that is decoded.
pub(crate) fn is_multi_page_tiff(path: &str) -> Result<bool> {
    let reader = open_source_reader(path)?;
    if reader.format() != Some(ImageFormat::Tiff) {
        return Ok(false);
    }
    holds_more_pages(Decoder::new(reader.into_inner())?)
}

/// Looks for a page after the first image. A thumbnail or a mask is not one, and the list ends at
/// an entry that cannot be read: no other program would show what follows.
fn holds_more_pages<R: BufRead + Seek>(mut decoder: Decoder<R>) -> Result<bool> {
    let mut visited = Vec::new();
    let mut next = decoder.ifd_pointer();
    while let Some(pointer) = next.filter(|pointer| !visited.contains(pointer)) {
        let Ok(directory) = decoder.read_directory(pointer) else {
            break;
        };
        let mut tags = decoder.read_directory_tags(&directory);
        let new_type = tags.find_tag_unsigned::<u32>(Tag::NewSubfileType)?;
        let old_type = tags.find_tag_unsigned::<u32>(Tag::SubfileType)?;
        let is_page = new_type.is_none_or(|kind| kind & REDUCED_COPY_OR_MASK == 0)
            && old_type != Some(REDUCED_COPY);
        if is_page && !visited.is_empty() {
            return Ok(true);
        }
        visited.push(pointer);
        next = directory.next();
    }
    Ok(false)
}
