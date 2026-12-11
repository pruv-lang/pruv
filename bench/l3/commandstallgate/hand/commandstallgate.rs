pub fn probe_due(now: f64, started_at: f64, probe: f64) -> bool {
    now - started_at > probe
}

pub fn is_stalled(
    at: f64,
    started_at: f64,
    last_event_at: f64,
    cpu: f64,
    baseline_cpu: f64,
    stall: f64,
    quiet: f64,
) -> bool {
    at - started_at >= stall && at - last_event_at >= quiet && cpu - baseline_cpu < 1.0
}
