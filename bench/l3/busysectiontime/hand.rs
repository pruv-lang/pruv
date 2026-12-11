pub fn elapsed_seconds(now: f64, started_at: f64) -> f64 {
    ((now - started_at) / 1000.0).floor()
}

pub fn remaining_visible_ms(now: f64, shown_at: f64) -> f64 {
    400.0 - (now - shown_at)
}
