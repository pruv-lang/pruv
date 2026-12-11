pub fn announcement_delay(now: i64, first_at: i64, wrote_at: i64) -> i64 {
    let quiet = now + 1_000;
    let burst = first_at + 5_000;
    let write = wrote_at + 5_000;
    let candidate = if quiet < burst { quiet } else { burst };
    let due = if candidate > write { candidate } else { write };
    if due > now {
        due - now
    } else {
        0
    }
}
