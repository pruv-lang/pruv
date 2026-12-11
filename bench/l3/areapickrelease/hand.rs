pub fn label_top(y: f64, height: f64) -> f64 {
    if y >= 22.0 {
        y - 22.0
    } else {
        (y + height) + 2.0
    }
}

pub fn reject_release(width: f64, height: f64) -> bool {
    width < 4.0 || height < 4.0
}
