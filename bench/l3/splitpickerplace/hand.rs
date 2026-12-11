pub fn invalid_anchor(disabled: bool, width: f64, height: f64) -> bool {
    disabled || width == 0.0 || height == 0.0
}

pub fn picker_left(right: f64, picker_width: f64, inner_width: f64) -> f64 {
    (right - picker_width).min((inner_width - picker_width) - 4.0).max(4.0)
}

pub fn picker_top(bottom: f64) -> f64 {
    bottom + 4.0
}
