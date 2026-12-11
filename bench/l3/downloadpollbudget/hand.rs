use std::cmp::{max, min};

pub fn poll_deadline(initial_now: i64, armed_at: i64, limit: i64) -> i64 {
    min(initial_now + 1_000, armed_at + limit)
}

/// The polling guard ran before the caller took timer_now.
pub fn poll_delay(poll_ms: i64, deadline: i64, timer_now: i64) -> i64 {
    max(1, min(poll_ms, deadline - timer_now))
}
