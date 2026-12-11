#[inline]
pub fn poll_left(until: f64, sample: f64) -> f64 {
    until - sample
}

#[inline]
pub fn poll_expired(left: f64) -> bool {
    left <= 0.0
}

#[inline]
pub fn poll_delay(left: f64) -> f64 {
    if left > 100.0 { 100.0 } else { left }
}
