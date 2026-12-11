pub fn update_exit_delay(sent: Option<f64>, now: f64) -> f64 {
    match sent {
        None => 100.0,
        Some(at) => 100.0_f64.max(1500.0 - (now - at)),
    }
}
