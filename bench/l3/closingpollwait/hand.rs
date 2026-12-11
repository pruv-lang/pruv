pub fn poll_wait(left_ms: i64) -> i64 {
    if left_ms <= 100 { left_ms } else { 100 }
}
