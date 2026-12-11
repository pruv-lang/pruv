pub fn remaining_delay(until: f64, now: f64, started: f64) -> f64 {
    let remaining = until - (now - started);
    if remaining <= 0.0 {
        0.0
    } else {
        remaining
    }
}
