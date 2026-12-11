pub fn expected_right(right: f64, scrollbar: f64, resizable_multiline: bool) -> f64 {
    right - scrollbar - 4.0 - if resizable_multiline { 16.0 } else { 0.0 }
}

pub fn aligned(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= 2.0
}
