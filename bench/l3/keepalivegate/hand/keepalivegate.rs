pub fn default_max() -> usize {
    return 2;
}

pub fn default_value(option: i64) -> i64 {
    if option == 0 { return 90000; }
    if option == 1 { return 1073741824; }
    if option == 2 { return 300000; }
    return 4294967296;
}

pub fn age_secs(age_ms: i64) -> i64 {
    if age_ms < 0 { return -1 - (-1 - age_ms) / 1000; }
    return age_ms / 1000;
}

pub fn take_gate(parkable: i64, same_fp: i64, same_thread: i64, now_at: i64,
                 expires_at: i64, reusable: i64, revalidate: i64, blocked: i64,
                 still_reusable: i64) -> i64 {
    if parkable == 0 { return 1; }
    if same_fp == 0 { return 2; }
    if same_thread == 0 { return 3; }
    if now_at > expires_at { return 4; }
    if reusable == 0 { return 5; }
    if revalidate == 2 { return 6; }
    if revalidate == 1 {
        if blocked == 1 { return 7; }
        if still_reusable == 0 { return 5; }
    }
    return 0;
}

pub fn park_gate(parkable: i64, reusable: i64, blocked: i64, mem: i64,
                 min_mem: i64, closing_before: usize, max: usize) -> i64 {
    if parkable == 0 { return 1; }
    if reusable == 0 { return 2; }
    if blocked == 1 { return 3; }
    if mem < min_mem { return 4; }
    if closing_before >= max { return 5; }
    return 0;
}

pub fn idle_pick(mem: i64, long_bytes: i64, idle: i64, long_idle: i64) -> i64 {
    if mem >= long_bytes { return long_idle; }
    return idle;
}

pub fn evict_count(kept: usize, closing_before: usize, max: usize) -> usize {
    if closing_before >= max { return 0; }
    let room = max - closing_before;
    let mut remaining = kept;
    while remaining >= room {
        remaining = remaining - 1;
    }
    return kept - remaining;
}

pub fn evict_index(parked_at: &[i64]) -> usize {
    let n = parked_at.len();
    if n == 0 { return 0; }
    let mut oldest = 0;
    let mut i = 1;
    while i < n {
        if parked_at[i] < parked_at[oldest] { oldest = i; }
        i = i + 1;
    }
    return oldest;
}

pub fn expiry(parked_at: i64, chosen_idle: i64) -> i64 {
    return parked_at + chosen_idle;
}
