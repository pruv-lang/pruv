const MIN_WIDTH: f64 = 320.0;
const CENTER_MIN: f64 = 360.0;
const MAX_RATIO: f64 = 0.7;

// Round toward the upper integer at a tie and retain the sign of zero.
#[inline]
fn round_css_pixel(width: f64) -> f64 {
    let floor = width.floor();
    let rounded = if width - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    };
    if rounded == 0.0 {
        rounded.copysign(width)
    } else {
        rounded
    }
}

pub fn clamp_width(width: f64, area: f64) -> f64 {
    let ceiling = (area * MAX_RATIO).floor().min(area - CENTER_MIN).max(MIN_WIDTH);
    round_css_pixel(width).min(ceiling).max(MIN_WIDTH)
}
