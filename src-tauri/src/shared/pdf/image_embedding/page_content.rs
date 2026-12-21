//! What a page that shows images is made of: the operators that draw each one, and the page object.

use lopdf::{Dictionary, Document as PdfDoc, Object, ObjectId, Stream};

use super::QuarterTurn;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The matrix that turns the unit square of an image and makes it fill `rect`.
fn image_matrix(rect: PdfRect, rotation: QuarterTurn) -> [f64; 6] {
    let PdfRect {
        x,
        y,
        width,
        height,
    } = rect;
    match rotation {
        QuarterTurn::Identity => [width, 0.0, 0.0, height, x, y],
        QuarterTurn::Clockwise90 => [0.0, -height, width, 0.0, x, y + height],
        QuarterTurn::HalfTurn => [-width, 0.0, 0.0, -height, x + width, y + height],
        QuarterTurn::Clockwise270 => [0.0, height, -width, 0.0, x + width, y],
    }
}

/// The operators that draw the image a page calls `name`, turned, in `rect`.
pub(super) fn draw_image(name: &str, rect: PdfRect, rotation: QuarterTurn) -> String {
    let [a, b, c, d, e, f] = image_matrix(rect, rotation);
    format!("{a:.4} {b:.4} {c:.4} {d:.4} {e:.4} {f:.4} cm /{name} Do")
}

/// Adds a page whose `content` draws the images that `xobjects` names.
pub(super) fn add_page(
    doc: &mut PdfDoc,
    media_box: [Object; 4],
    xobjects: Dictionary,
    content: String,
) -> ObjectId {
    let content_id = doc.add_object(Stream::new(Dictionary::new(), content.into_bytes()));

    let mut resources = Dictionary::new();
    resources.set("XObject", Object::Dictionary(xobjects));

    let mut page = Dictionary::new();
    page.set("Type", Object::Name(b"Page".to_vec()));
    page.set("MediaBox", Object::Array(media_box.to_vec()));
    page.set("Resources", Object::Dictionary(resources));
    page.set("Contents", Object::Reference(content_id));
    doc.add_object(Object::Dictionary(page))
}

#[cfg(test)]
mod tests {
    use super::{PdfRect, QuarterTurn, image_matrix};

    #[test]
    fn every_rotation_anchors_inside_the_draw_rectangle() {
        let rect = PdfRect {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 50.0,
        };
        for (rotation, matrix) in [
            (QuarterTurn::Identity, [100.0, 0.0, 0.0, 50.0, 10.0, 20.0]),
            (
                QuarterTurn::Clockwise90,
                [0.0, -50.0, 100.0, 0.0, 10.0, 70.0],
            ),
            (
                QuarterTurn::HalfTurn,
                [-100.0, 0.0, 0.0, -50.0, 110.0, 70.0],
            ),
            (
                QuarterTurn::Clockwise270,
                [0.0, 50.0, -100.0, 0.0, 110.0, 20.0],
            ),
        ] {
            assert_eq!(image_matrix(rect, rotation), matrix, "{rotation:?}");
        }
    }
}
