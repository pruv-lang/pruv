pub struct ReconnectStep {
    pub delay_ms: i64,
    pub next_backoff_ms: i64,
}

pub fn reconnect_step(backoff_ms: i64, sample: f64) -> ReconnectStep {
    let jitter = (sample * 200.0).floor() as i64;
    let delay_ms = backoff_ms + jitter;
    let doubled = backoff_ms * 2;
    let next_backoff_ms = if doubled < 15_000 { doubled } else { 15_000 };
    ReconnectStep { delay_ms, next_backoff_ms }
}
