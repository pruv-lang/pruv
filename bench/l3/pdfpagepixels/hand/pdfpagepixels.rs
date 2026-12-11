#[derive(Debug, PartialEq)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn different_channel(value: i64, backdrop: i64) -> bool {
    let delta = value - backdrop;
    delta > 24 || delta < -24
}

fn different_rgb(pixels: &[u8], offset: usize) -> bool {
    different_channel(i64::from(pixels[offset]), i64::from(pixels[0]))
        || different_channel(i64::from(pixels[offset + 1]), i64::from(pixels[1]))
        || different_channel(i64::from(pixels[offset + 2]), i64::from(pixels[2]))
}

#[inline(never)]
pub fn painted(empty: bool, width: usize, height: usize, pixels: &[u8]) -> bool {
    if empty {
        return false;
    }
    let count = width * height;
    let end = count * 4;
    if count == 0 || pixels.len() < end {
        return false;
    }
    let mut different = 0;
    let mut offset = 4;
    while offset < end {
        if different_rgb(pixels, offset) {
            different += 1;
        }
        offset += 4;
    }
    different as f64 >= count as f64 * 0.03
}

pub fn trim_backdrop(width: usize, height: usize, scale: Option<f64>, pixels: &[u8]) -> Option<Crop> {
    let scale = scale.filter(|&value| value != 0.0 && !value.is_nan()).unwrap_or(1.0);
    if width < 16 || height < 16 || pixels.len() < width * height * 4 {
        return None;
    }
    let is_page = |x, y| different_rgb(pixels, (y * width + x) * 4);
    let rows = [height / 4, height / 2, height * 3 / 4];
    let cols = [width / 4, width / 2, width * 3 / 4];
    let (mut left, mut right) = (width, None);
    let (mut top, mut bottom) = (height, None);
    for y in rows {
        for x in 0..width {
            if is_page(x, y) {
                left = left.min(x);
                break;
            }
        }
        for x in (0..width).rev() {
            if is_page(x, y) {
                right = Some(right.map_or(x, |edge: usize| edge.max(x)));
                break;
            }
        }
    }
    for x in cols {
        for y in 0..height {
            if is_page(x, y) {
                top = top.min(y);
                break;
            }
        }
        for y in (0..height).rev() {
            if is_page(x, y) {
                bottom = Some(bottom.map_or(y, |edge: usize| edge.max(y)));
                break;
            }
        }
    }
    let (right, bottom) = (right?, bottom?);
    if right < left || bottom < top
        || (left == 0 && top == 0 && right == width - 1 && bottom == height - 1)
    {
        return None;
    }
    let x0 = (left as f64 / scale).floor();
    let y0 = (top as f64 / scale).floor();
    let x1 = ((right + 1) as f64 / scale).ceil();
    let y1 = ((bottom + 1) as f64 / scale).ceil();
    Some(Crop { x: x0, y: y0, width: x1 - x0, height: y1 - y0 })
}
