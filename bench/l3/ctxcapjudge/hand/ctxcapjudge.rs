pub fn context_cap_tokens() -> i64 { 250000 }
pub fn auto_compact_default() -> i64 { 150000 }
pub fn legacy_percent_0() -> i64 { 50 }
pub fn legacy_tokens_0() -> i64 { 150000 }
pub fn legacy_percent_1() -> i64 { 70 }
pub fn legacy_tokens_1() -> i64 { 250000 }

pub fn effective(has_stored: bool, stored: i64) -> i64 {
    if !has_stored { return auto_compact_default(); }
    if stored == 0 { return -1; }
    return stored;
}

pub fn to_phone(has: bool, tokens: i64) -> i64 {
    if !has { return -1; }
    if tokens == legacy_tokens_0() { return legacy_percent_0(); }
    if tokens == legacy_tokens_1() { return legacy_percent_1(); }
    return legacy_percent_0();
}

pub fn from_phone(has: bool, percent: i64) -> i64 {
    if !has { return -1; }
    if percent == legacy_percent_0() { return legacy_tokens_0(); }
    if percent == legacy_percent_1() { return legacy_tokens_1(); }
    return legacy_tokens_0();
}

pub fn of_request(is_tokens: bool, has: bool, value: i64) -> i64 {
    if !has { return -1; }
    if is_tokens { return value; }
    return from_phone(has, value);
}

pub fn context_level(tokens: i64, has_threshold: bool, threshold: i64) -> i64 {
    if tokens >= context_cap_tokens() { return 2; }
    if has_threshold && tokens >= threshold { return 1; }
    return 0;
}

pub fn last_exec(has_exec: &[i64]) -> i64 {
    let mut i: i64 = has_exec.len() as i64;
    while i > 0 {
        i = i - 1;
        if has_exec[i as usize] != 0 { return i; }
    }
    return -1;
}

pub fn last_max(has_exec: &[i64], same_slot: &[i64], has_max: &[i64]) -> i64 {
    if has_exec.len() != same_slot.len() || has_exec.len() != has_max.len() { return -1; }
    let mut i: i64 = has_exec.len() as i64;
    while i > 0 {
        i = i - 1;
        if has_exec[i as usize] != 0 && same_slot[i as usize] != 0 && has_max[i as usize] != 0 { return i; }
    }
    return -1;
}

pub fn compacted_already(thread_ids: &Vec<String>, not_summary: &[i64],
                        after_ids: &Vec<String>, auto_failed: &[i64], thread: &str, turn: &str) -> bool {
    let n: i64 = thread_ids.len() as i64;
    if n != not_summary.len() as i64 || n != after_ids.len() as i64 || n != auto_failed.len() as i64 { return false; }
    let mut i: i64 = n;
    while i > 0 {
        i = i - 1;
        if not_summary[i as usize] != 0 && thread_ids[i as usize] == thread {
            return after_ids[i as usize] == turn || auto_failed[i as usize] != 0;
        }
    }
    return false;
}

pub fn at_cap(restarting: bool, blocked: bool, completed: bool, is_last: bool, cap_reached: bool) -> bool {
    return !restarting && !blocked && completed && is_last && cap_reached;
}

pub fn after_compaction(is_auto: bool, is_completed: bool, is_failed: bool, temporary: bool,
                        run_as: bool, has_last: bool, last_is_after: bool) -> bool {
    return is_auto && (is_completed || is_failed) && !temporary && !run_as && has_last && last_is_after;
}

pub fn cap_fast_reject(has_exec: bool, has_tokens: bool, tokens: i64, is_last: bool,
                       rec_after: &Vec<String>, rec_completed: &[i64], turn: &str) -> bool {
    if rec_after.len() != rec_completed.len() { return false; }
    if !has_exec || !has_tokens || tokens >= context_cap_tokens() || !is_last { return false; }
    let n: i64 = rec_after.len() as i64;
    let mut i: i64 = 0;
    while i < n {
        if rec_after[i as usize] == turn && rec_completed[i as usize] != 0 { return false; }
        i = i + 1;
    }
    return true;
}

pub fn cap_full(has_tokens: bool, tokens: i64) -> bool {
    return has_tokens && tokens >= context_cap_tokens();
}

pub fn drain_code(started: bool, active: bool) -> i64 {
    if started && !active { return 1; }
    return 0;
}
