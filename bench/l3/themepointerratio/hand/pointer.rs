pub fn pointer_ratio(value: f64, extent: f64) -> f64 {
    if extent <= 0.0 {
        return 0.0;
    }
    let ratio = value / extent;
    // Ordered comparisons canonicalize both signed zeros to positive zero.
    if ratio > 0.0 {
        if ratio < 1.0 { ratio } else { 1.0 }
    } else {
        0.0
    }
}
