pub fn command_max() -> i64 {
    2000
}

pub fn session_max() -> i64 {
    200
}

pub fn value_max() -> i64 {
    4000
}

pub fn default_idle() -> i64 {
    120
}

pub fn default_retry_max() -> i64 {
    3
}

pub fn default_retry_delay() -> i64 {
    5
}

pub fn default_ai_daily() -> i64 {
    10
}

pub fn idle_min() -> i64 {
    10
}

pub fn idle_max() -> i64 {
    3600
}

pub fn retry_max_min() -> i64 {
    0
}

pub fn retry_max_max() -> i64 {
    10
}

pub fn retry_delay_min() -> i64 {
    1
}

pub fn retry_delay_max() -> i64 {
    3600
}

pub fn ai_daily_min() -> i64 {
    0
}

pub fn ai_daily_max() -> i64 {
    1000
}

pub fn max_depth_min() -> i64 {
    0
}

pub fn max_depth_max() -> i64 {
    20
}

pub fn max_per_root_min() -> i64 {
    1
}

pub fn max_per_root_max() -> i64 {
    1000
}

pub fn max_per_hour_min() -> i64 {
    1
}

pub fn max_per_hour_max() -> i64 {
    10000
}

pub fn within(is_int: bool, value: i64, min: i64, max: i64) -> bool {
    is_int && min <= value && value <= max
}

fn is_space(byte: u8) -> bool {
    byte == 32 || (byte >= 9 && byte <= 13)
}

fn trim_start(s: &str) -> usize {
    let mut start = 0;
    while start < s.len() && is_space(s.as_bytes()[start]) {
        start += 1;
    }
    start
}

fn trim_end(s: &str, start: usize) -> usize {
    let mut end = s.len();
    while end > start && is_space(s.as_bytes()[end - 1]) {
        end -= 1;
    }
    end
}

pub fn trim_range(s: &str) -> Vec<i64> {
    let start = trim_start(s);
    let end = trim_end(s, start);
    let mut out = Vec::new();
    out.push(start as i64);
    out.push(end as i64);
    out
}

fn width(byte: u8) -> i64 {
    if byte >= 128 && byte <= 191 {
        return 0;
    }
    if byte >= 240 {
        return 2;
    }
    1
}

fn units(s: &str, start: usize, end: usize) -> i64 {
    let mut count = 0;
    let mut i = start;
    while i < end {
        count += width(s.as_bytes()[i]);
        i += 1;
    }
    count
}

fn control_at(s: &str, i: usize, end: usize, allow_tab: bool) -> bool {
    let byte = s.as_bytes()[i];
    (byte < 32 && (byte != 9 || !allow_tab))
        || byte == 127
        || (byte == 194 && i + 1 < end && s.as_bytes()[i + 1] >= 128 && s.as_bytes()[i + 1] <= 159)
        || (byte == 226 && i + 2 < end && s.as_bytes()[i + 1] == 128
            && (s.as_bytes()[i + 2] == 168 || s.as_bytes()[i + 2] == 169))
}

fn has_control(s: &str, start: usize, end: usize, allow_tab: bool) -> bool {
    let mut i = start;
    while i < end {
        if control_at(s, i, end, allow_tab) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn command_code(command: &str) -> i64 {
    let start = trim_start(command);
    let end = trim_end(command, start);
    let count = units(command, start, end);
    if count < 1 || count > command_max() {
        return 1;
    }
    if has_control(command, start, end, true) {
        return 2;
    }
    0
}

pub fn deliver_code(has: bool, session_id: &str, has_prefix: bool, prefix_is_string: bool, prefix: &str) -> i64 {
    if !has {
        return 0;
    }
    let start = trim_start(session_id);
    let end = trim_end(session_id, start);
    if start == end || units(session_id, start, end) > session_max()
        || has_control(session_id, start, end, false)
    {
        return 3;
    }
    if has_prefix && (!prefix_is_string || units(prefix, 0, prefix.len()) > value_max()) {
        return 3;
    }
    0
}

pub fn numbers_code(idle_int: bool, idle: i64, retry_int: bool, retry: i64,
    delay_int: bool, delay: i64, ai_int: bool, ai: i64) -> i64 {
    if !(within(idle_int, idle, idle_min(), idle_max())
        && within(retry_int, retry, retry_max_min(), retry_max_max())
        && within(delay_int, delay, retry_delay_min(), retry_delay_max())
        && within(ai_int, ai, ai_daily_min(), ai_daily_max())) {
        return 3;
    }
    0
}

pub fn chain_code(has_chain: bool, depth_int: bool, depth: i64,
    root_int: bool, root: i64, hour_int: bool, hour: i64) -> i64 {
    if has_chain && !(within(depth_int, depth, max_depth_min(), max_depth_max())
        && within(root_int, root, max_per_root_min(), max_per_root_max())
        && within(hour_int, hour, max_per_hour_min(), max_per_hour_max())) {
        return 3;
    }
    0
}

pub fn check_all(command: &str, idle_int: bool, idle: i64, retry_int: bool, retry: i64,
    delay_int: bool, delay: i64, ai_int: bool, ai: i64,
    has: bool, session_id: &str, has_prefix: bool, prefix_is_string: bool, prefix: &str, has_chain: bool, depth_int: bool, depth: i64,
    root_int: bool, root: i64, hour_int: bool, hour: i64) -> i64 {
    let command_result = command_code(command);
    if command_result != 0 {
        return command_result;
    }
    let numbers_result = numbers_code(idle_int, idle, retry_int, retry, delay_int, delay, ai_int, ai);
    if numbers_result != 0 {
        return numbers_result;
    }
    let deliver_result = deliver_code(has, session_id, has_prefix, prefix_is_string, prefix);
    if deliver_result != 0 {
        return deliver_result;
    }
    chain_code(has_chain, depth_int, depth, root_int, root, hour_int, hour)
}

pub fn keep_prefix(has_prefix: bool, prefix: &str) -> bool {
    has_prefix && prefix.len() > 0
}

pub fn merge_pick(patch_state: i64, has_stored: bool) -> i64 {
    if patch_state == 2 {
        return 3;
    }
    if patch_state == 1 {
        return 2;
    }
    if has_stored {
        return 1;
    }
    0
}
