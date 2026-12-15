use super::QuarterTurn;

pub(super) fn rotated_dimensions(
    width_px: u32,
    height_px: u32,
    quarter_turn: QuarterTurn,
) -> (u32, u32) {
    if quarter_turn.swaps_dimensions() {
        (height_px, width_px)
    } else {
        (width_px, height_px)
    }
}
