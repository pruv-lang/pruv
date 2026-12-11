pub fn poll_recent(first: bool, now: f64, last_read: f64) -> bool {
    !first && now - last_read <= 10_000.0
}

pub fn poll_delay(now: f64, last_capture: f64) -> u64 {
    if now - last_capture < 10_000.0 {
        2000
    } else {
        5000
    }
}
