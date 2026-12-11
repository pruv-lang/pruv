pub fn relay_delay(fast: bool, same: u64, now: i64, input_at: i64) -> u64 {
    if fast {
        return 30;
    }
    if same == 0 {
        if now - input_at < 2_000 {
            return 40;
        }
        return 150;
    }
    if same >= 5 {
        return 1_000;
    }
    let base: u64 = 100;
    base << (same - 1)
}
