/// Count the expired insertion-order prefix. A clock rollback may leave an
/// expired timestamp after the first retained timestamp.
pub fn expired_prefix(history: &[i64], now: i64) -> usize {
    let cutoff = now - 60_000;
    let mut count = 0;
    for &timestamp in history {
        if timestamp >= cutoff {
            return count;
        }
        count += 1;
    }
    count
}
