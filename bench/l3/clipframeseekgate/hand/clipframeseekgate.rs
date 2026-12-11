pub fn target_seconds(ms: f64) -> f64 {
    ms / 1000.0
}

pub fn is_near(current: f64, target: f64) -> bool {
    (current - target).abs() < 0.0005
}
