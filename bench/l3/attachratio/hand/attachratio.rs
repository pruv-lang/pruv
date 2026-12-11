/// Returns an upload ratio for nonnegative, JavaScript-safe integer byte counts.
pub fn upload_ratio(size: i64, sent: i64, done: bool) -> f64 {
    if size > 0 {
        1.0_f64.min(sent as f64 / size as f64)
    } else if done {
        1.0
    } else {
        0.0
    }
}
