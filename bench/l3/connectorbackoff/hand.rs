pub fn delay_after_close(delay: i64, elapsed: i64) -> i64 {
    if elapsed >= 60_000 {
        return 5_000;
    }
    delay
}

pub fn advance_delay(delay: i64) -> i64 {
    let doubled = delay * 2;
    if doubled > 300_000 {
        return 300_000;
    }
    doubled
}
