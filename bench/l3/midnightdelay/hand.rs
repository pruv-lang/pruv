// Both arguments are valid ECMAScript Date timestamps in milliseconds.
pub fn midnight_delay(now_ms: i64, next_local_midnight_ms: i64) -> i64 {
    let difference = next_local_midnight_ms - now_ms;
    if difference > 0 {
        difference + 1_000
    } else {
        1_000
    }
}
