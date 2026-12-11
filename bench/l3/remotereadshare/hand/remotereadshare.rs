pub fn share_eligible(now: f64, started_at: f64) -> bool {
    let elapsed = now - started_at;
    elapsed <= 1000.0
}
