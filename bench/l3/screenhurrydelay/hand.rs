pub fn timeout_delay(deadline: f64, now: f64) -> f64 {
    let remaining = deadline - now;
    if remaining <= 0.0 { 0.0 } else { remaining }
}

pub fn hurry_delay(deadline: f64, now: f64) -> f64 {
    let remaining = (deadline - 3000.0) - now;
    if remaining <= 0.0 { 0.0 } else { remaining }
}
