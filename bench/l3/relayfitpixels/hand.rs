pub fn fit_scale(width: f64, height: f64, source_width: f64, source_height: f64) -> f64 {
    (width / source_width).min(height / source_height)
}

pub fn fit_extent(source: f64, scale: f64) -> f64 {
    (source * scale).floor().max(1.0)
}
