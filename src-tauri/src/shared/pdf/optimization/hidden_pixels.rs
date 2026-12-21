use crate::shared::raster_compression::Raster;

/// Gives the pixels that a soft mask hides the color of the visible ones around them.
///
/// Nobody sees them, but a JPEG and a smaller size mix every pixel with its neighbors: left as they
/// are, usually black, they would darken the border of what the mask shows. `mask` has a sample for
/// each pixel of the raster, zero for the hidden ones.
pub(super) fn spread_visible_colors(raster: Raster, mask: &[u8]) -> Raster {
    let (width, height, color) = (raster.width(), raster.height(), raster.color());
    let mut data = raster.into_data();
    if mask.contains(&0) && mask.iter().any(|&opacity| opacity > 0) {
        let grid = Grid {
            width: width as usize,
            height: height as usize,
            channels: color.components(),
        };
        fill_hidden(&mut data, mask, grid);
    }
    Raster::new(width, height, color, data)
}

/// How the samples of a picture are laid out.
#[derive(Clone, Copy)]
struct Grid {
    width: usize,
    height: usize,
    channels: usize,
}

impl Grid {
    /// The layout of the same picture at half its size.
    fn halved(self) -> Self {
        Self {
            width: self.width.div_ceil(2),
            height: self.height.div_ceil(2),
            channels: self.channels,
        }
    }

    /// The pixels of the two by two square that starts at (x, y), fewer at the far borders.
    fn square(self, (x, y): (usize, usize)) -> impl Iterator<Item = usize> {
        (y..self.height.min(y + 2))
            .flat_map(move |row| row * self.width + x..row * self.width + self.width.min(x + 2))
    }
}

/// Gives each hidden pixel the color of the visible ones around it, averaged at half the size.
fn fill_hidden(data: &mut [u8], opacity: &[u8], grid: Grid) {
    let halves = average_halves(data, opacity, grid);
    let halves_width = grid.halved().width;
    let pixels = data
        .chunks_exact_mut(grid.channels)
        .zip(opacity)
        .enumerate();
    for (index, (pixel, _)) in pixels.filter(|(_, (_, opacity))| **opacity == 0) {
        let source = index / grid.width / 2 * halves_width + index % grid.width / 2;
        pixel.copy_from_slice(&halves[source * grid.channels..][..grid.channels]);
    }
}

/// Averages the visible pixels two by two, and fills in turn the pixels that show none of them.
fn average_halves(data: &[u8], opacity: &[u8], grid: Grid) -> Vec<u8> {
    let mut halves = Vec::with_capacity(data.len().div_ceil(4));
    let mut halves_opacity = Vec::with_capacity(opacity.len().div_ceil(4));
    for y in (0..grid.height).step_by(2) {
        for x in (0..grid.width).step_by(2) {
            let (average, visible) = average_square(data, opacity, grid, (x, y));
            halves.extend_from_slice(&average[..grid.channels]);
            halves_opacity.push(visible);
        }
    }
    if halves_opacity.contains(&0) {
        fill_hidden(&mut halves, &halves_opacity, grid.halved());
    }
    halves
}

/// The average color of a two by two square, where a pixel counts for as much as it is visible,
/// and how visible the square is: zero only when all of it is hidden.
fn average_square(
    data: &[u8],
    opacity: &[u8],
    grid: Grid,
    corner: (usize, usize),
) -> ([u8; 4], u8) {
    let mut sums = [0_u32; 4];
    let mut total = 0;
    grid.square(corner).for_each(|index| {
        let weight = u32::from(opacity[index]);
        total += weight;
        let pixel = &data[index * grid.channels..][..grid.channels];
        for (sum, &sample) in sums.iter_mut().zip(pixel) {
            *sum += weight * u32::from(sample);
        }
    });
    let average = sums.map(|sum| (sum / total.max(1)) as u8);
    (average, total.div_ceil(4) as u8)
}

#[cfg(test)]
mod tests {
    use super::spread_visible_colors;
    use crate::shared::raster_compression::{Raster, RasterColor};

    /// Black where hidden; two colors where visible, on the left and on the right.
    fn picture(width: usize, height: usize) -> (Raster, Vec<u8>) {
        let mut data = Vec::new();
        let mut mask = Vec::new();
        for index in 0..width * height {
            let (x, y) = (index % width, index / width);
            let visible = y >= height / 2 && (x < 3 || x >= width - 3);
            mask.push(if visible { 200 } else { 0 });
            data.extend(match (visible, x < width / 2) {
                (false, _) => [0, 0, 0],
                (true, true) => [200, 60, 30],
                (true, false) => [20, 90, 220],
            });
        }
        let raster = Raster::new(width as u32, height as u32, RasterColor::Rgb, data);
        (raster, mask)
    }

    #[test]
    fn hidden_pixels_take_the_nearest_visible_color_and_visible_ones_stay() {
        // Odd sides, where the last column and row have no pair.
        let (width, height) = (37, 23);
        let (raster, mask) = picture(width, height);
        let before = raster.data().to_vec();

        let filled = spread_visible_colors(raster, &mask);

        let pixel = |data: &[u8], x: usize, y: usize| {
            <[u8; 3]>::try_from(&data[(y * width + x) * 3..][..3]).expect("three samples")
        };
        for y in 0..height {
            for x in 0..width {
                let filled = pixel(filled.data(), x, y);
                if mask[y * width + x] > 0 {
                    assert_eq!(filled, pixel(&before, x, y), "({x}, {y})");
                }
                assert_ne!(filled, [0, 0, 0], "({x}, {y})");
            }
        }
        assert_eq!(pixel(filled.data(), 1, height / 2 - 1), [200, 60, 30]);
        assert_eq!(
            pixel(filled.data(), width - 1, height / 2 - 1),
            [20, 90, 220]
        );
    }

    #[test]
    fn a_mask_that_hides_nothing_or_everything_changes_nothing() {
        for opacity in [0, 255] {
            let (raster, mask) = picture(8, 8);
            let before = raster.data().to_vec();

            let after = spread_visible_colors(raster, &vec![opacity; mask.len()]);

            assert_eq!(after.data(), before);
        }
    }
}
