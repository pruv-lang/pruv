const WAIT_MS: f64 = 7000.0;
const MARGIN_MS: f64 = 1500.0;

pub struct Reading {
    pub deadline: f64,
    pub now: f64,
}

pub fn wait_within(reading: Option<Reading>) -> f64 {
    let Some(reading) = reading else {
        return WAIT_MS;
    };
    let remaining = reading.deadline - reading.now - MARGIN_MS;
    if remaining <= 0.0 {
        0.0
    } else if remaining >= WAIT_MS {
        WAIT_MS
    } else {
        remaining
    }
}
