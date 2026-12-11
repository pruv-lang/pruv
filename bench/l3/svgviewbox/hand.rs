const VIEW_PIXELS: f64 = 4_194_304.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

pub fn raster_side(value: f64) -> f64 {
    // Both rounding rules agree at nonnegative inputs. The minimum masks any
    // different negative tie. Keep NaN, as JS Math.max does.
    let even = (value / 2.0).round() * 2.0;
    if even < 2.0 { 2.0 } else { even }
}

/// The three dimensions are positive and finite.
pub fn view_box(width: f64, height: f64, side: f64) -> Size {
    let mut scale = side / width.max(height);
    if width * height * scale * scale > VIEW_PIXELS {
        scale = (VIEW_PIXELS / (width * height)).sqrt();
    }
    Size {
        width: raster_side(width * scale),
        height: raster_side(height * scale),
    }
}
