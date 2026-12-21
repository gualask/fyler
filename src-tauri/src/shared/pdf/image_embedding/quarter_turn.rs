use image::DynamicImage;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Rotation expressed in clockwise 90-degree steps.
///
/// On the wire it is the number of steps, `0..=3`: every workflow that takes a rotation from the
/// frontend reads this one value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum QuarterTurn {
    #[default]
    Identity,
    Clockwise90,
    HalfTurn,
    Clockwise270,
}

impl QuarterTurn {
    const fn steps(self) -> u8 {
        match self {
            Self::Identity => 0,
            Self::Clockwise90 => 1,
            Self::HalfTurn => 2,
            Self::Clockwise270 => 3,
        }
    }

    pub const fn degrees(self) -> i32 {
        match self {
            Self::Identity => 0,
            Self::Clockwise90 => 90,
            Self::HalfTurn => 180,
            Self::Clockwise270 => 270,
        }
    }

    /// The size a picture has once turned, or had before: the same sides swap both ways.
    pub const fn rotated_dimensions(self, width: u32, height: u32) -> (u32, u32) {
        match self {
            Self::Identity | Self::HalfTurn => (width, height),
            Self::Clockwise90 | Self::Clockwise270 => (height, width),
        }
    }

    /// Turns the pixels of an image by this rotation.
    pub(crate) fn rotate_image(self, image: DynamicImage) -> DynamicImage {
        match self {
            Self::Identity => image,
            Self::Clockwise90 => image.rotate90(),
            Self::HalfTurn => image.rotate180(),
            Self::Clockwise270 => image.rotate270(),
        }
    }
}

impl Serialize for QuarterTurn {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u8(self.steps())
    }
}

impl<'de> Deserialize<'de> for QuarterTurn {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        match u8::deserialize(deserializer)? {
            0 => Ok(Self::Identity),
            1 => Ok(Self::Clockwise90),
            2 => Ok(Self::HalfTurn),
            3 => Ok(Self::Clockwise270),
            value => Err(D::Error::custom(format!(
                "quarter turn must be between 0 and 3, got {value}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use image::{DynamicImage, GenericImageView, Rgb, RgbImage};

    use super::QuarterTurn;

    const TURNS: [(u8, QuarterTurn); 4] = [
        (0, QuarterTurn::Identity),
        (1, QuarterTurn::Clockwise90),
        (2, QuarterTurn::HalfTurn),
        (3, QuarterTurn::Clockwise270),
    ];

    #[test]
    fn quarter_turn_round_trips_as_a_number() {
        for (value, expected) in TURNS {
            let turn: QuarterTurn = serde_json::from_value(serde_json::json!(value))
                .expect("valid quarter turn should deserialize");
            assert_eq!(turn, expected);
            assert_eq!(
                serde_json::to_value(turn).unwrap(),
                serde_json::json!(value)
            );
        }
    }

    #[test]
    fn quarter_turn_rejects_out_of_range_values() {
        assert!(serde_json::from_value::<QuarterTurn>(serde_json::json!(4)).is_err());
    }

    #[test]
    fn each_step_is_ninety_degrees_and_odd_steps_swap_the_sides() {
        for (value, turn) in TURNS {
            assert_eq!(turn.degrees(), i32::from(value) * 90);
            let turned = if value % 2 == 1 { (2, 3) } else { (3, 2) };
            assert_eq!(turn.rotated_dimensions(3, 2), turned);
        }
    }

    #[test]
    fn rotating_an_image_moves_its_top_left_pixel_clockwise() {
        let marked = Rgb([255, 0, 0]);
        let mut pixels = RgbImage::new(3, 2);
        pixels.put_pixel(0, 0, marked);
        let image = DynamicImage::ImageRgb8(pixels);

        for (turn, dimensions, marked_at) in [
            (QuarterTurn::Identity, (3, 2), (0, 0)),
            (QuarterTurn::Clockwise90, (2, 3), (1, 0)),
            (QuarterTurn::HalfTurn, (3, 2), (2, 1)),
            (QuarterTurn::Clockwise270, (2, 3), (0, 2)),
        ] {
            let rotated = turn.rotate_image(image.clone());

            assert_eq!(rotated.dimensions(), dimensions, "{turn:?}");
            assert_eq!(
                rotated.to_rgb8().get_pixel(marked_at.0, marked_at.1),
                &marked,
                "{turn:?}"
            );
        }
    }
}
