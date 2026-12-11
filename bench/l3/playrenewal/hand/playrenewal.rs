pub fn renewal_expiry(issued_at: i64, now: i64) -> i64 {
    const IDLE_MS: i64 = 600_000;
    const MAX_LIFETIME_MS: i64 = 7_200_000;

    (now + IDLE_MS).min(issued_at + MAX_LIFETIME_MS)
}
