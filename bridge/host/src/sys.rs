//! Operating-system randomness and clocks.

use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Fill `out` from the operating system's secure random source. False on failure,
/// in which case the contents of `out` are unspecified.
pub fn random_bytes(out: &mut [u8]) -> bool {
    getrandom::fill(out).is_ok()
}

/// Wall-clock nanoseconds since the Unix epoch, as in `Date.now() * 1e6` at finer
/// resolution. It can go back when the system clock is set. Times before the
/// epoch give negative values. Saturates outside the i64 range.
pub fn now_ns() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_nanos()).unwrap_or(i64::MAX),
        Err(e) => i64::try_from(e.duration().as_nanos()).map_or(i64::MIN, |n| -n),
    }
}

/// Nanoseconds on a clock that never goes back, counted from the first call in
/// the process (so the first reading is near 0).
pub fn monotonic_ns() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = *START.get_or_init(Instant::now);
    i64::try_from(start.elapsed().as_nanos()).unwrap_or(i64::MAX)
}
