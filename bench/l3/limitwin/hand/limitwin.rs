pub struct Label { pub code: i64, pub n: i64 }
pub struct Usage { pub status: i64, pub input: i64, pub output: i64, pub cached: i64 }
pub struct Version { pub major: i64, pub minor: i64, pub patch: i64 }
struct Run { end: usize, value: i64 }

const STALE_MS: i64 = 1800000;
const SAFE: i64 = 9007199254740991;

pub fn window_order_index(id: &str) -> i64 {
    if id == "five_hour" { return 0; }
    if id == "seven_day" { return 1; }
    if id == "primary" { return 2; }
    if id == "secondary" { return 3; }
    return -1;
}

pub fn window_label_code(has_label: bool, minutes: i64, is_secondary: bool) -> Label {
    if has_label { return Label { code: 0, n: 0 }; }
    if minutes == 300 { return Label { code: 1, n: 0 }; }
    if minutes == 10080 { return Label { code: 2, n: 0 }; }
    if minutes == 1440 { return Label { code: 3, n: 0 }; }
    if minutes != 0 && minutes.rem_euclid(1440) == 0 { return Label { code: 4, n: minutes.div_euclid(1440) }; }
    if minutes != 0 && minutes.rem_euclid(60) == 0 { return Label { code: 5, n: minutes.div_euclid(60) }; }
    if minutes != 0 { return Label { code: 6, n: minutes }; }
    if is_secondary { return Label { code: 7, n: 0 }; }
    return Label { code: 8, n: 0 };
}

pub fn limit_level(used_micro: i64) -> i64 {
    if used_micro >= 100000000 { return 2; }
    if used_micro >= 80000000 { return 1; }
    return 0;
}

pub fn passed(resets_ms: Option<i64>, now_ms: i64) -> bool {
    match resets_ms {
        Some(reset) => { return reset <= now_ms; }
        None => { return false; }
    }
}

pub fn window_stale(checked_ms: Option<i64>, now_ms: i64) -> bool {
    match checked_ms {
        Some(checked) => { return now_ms - checked > STALE_MS; }
        None => { return false; }
    }
}

pub fn window_text_code(has_reset_at: bool, resets_ms: Option<i64>, checked_ms: Option<i64>,
                        now_ms: i64, has_reset_text: bool) -> i64 {
    if passed(resets_ms, now_ms) {
        match resets_ms {
            Some(reset) => {
                match checked_ms {
                    Some(checked) => { if checked > reset { return 0; } }
                    None => {}
                }
            }
            None => {}
        }
        return 1;
    }
    if has_reset_at { return 2; }
    if has_reset_text { return 3; }
    return 4;
}

fn window_rank(idx: i64, scoped: bool) -> i64 {
    let mut rank = 18;
    if 0 <= idx && idx <= 3 { rank = (idx + 1) * 2; }
    if scoped { rank = rank + 1; }
    return rank;
}

pub fn sorted_windows(order_idx: &[i64], has_scope: &[bool], scope_rank: &[i64]) -> Vec<i64> {
    let n = order_idx.len();
    let mut order = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let rank = window_rank(order_idx[i], has_scope[i]);
        order.push(i as i64);
        let mut at = i;
        while at > 0 {
            let previous = order[at - 1] as usize;
            let prior_rank = window_rank(order_idx[previous], has_scope[previous]);
            if prior_rank < rank || (prior_rank == rank && scope_rank[previous] <= scope_rank[i]) {
                break;
            }
            order[at] = previous as i64;
            order[at - 1] = i as i64;
            at = at - 1;
        }
        i = i + 1;
    }
    return order;
}

pub fn subscription(kind: &str) -> bool {
    return kind != "api-key" && kind != "bedrock";
}

pub fn top_window(passed: &[bool], has_scope: &[bool], used_micro: &[i64]) -> i64 {
    let mut best = -1;
    let mut i = 0;
    while i < passed.len() {
        if !passed[i] {
            if best < 0 {
                best = i as i64;
            } else {
                let prior = best as usize;
                if (has_scope[prior] && !has_scope[i]) ||
                   (has_scope[prior] == has_scope[i] && used_micro[i] > used_micro[prior]) {
                    best = i as i64;
                }
            }
        }
        i = i + 1;
    }
    return best;
}

fn bad_count(kind: i64, value: i64) -> bool {
    return kind == 2 || (kind == 1 && value < 0);
}

pub fn read_usage(usage_kind: i64, ik: i64, iv: i64, ok: i64, ov: i64, ck: i64, cv: i64) -> Usage {
    if usage_kind == 0 { return Usage { status: 0, input: 0, output: 0, cached: -1 }; }
    if usage_kind == 2 { return Usage { status: 2, input: 0, output: 0, cached: -1 }; }
    if bad_count(ik, iv) { return Usage { status: 3, input: 0, output: 0, cached: -1 }; }
    if bad_count(ok, ov) { return Usage { status: 4, input: 0, output: 0, cached: -1 }; }
    if bad_count(ck, cv) { return Usage { status: 5, input: 0, output: 0, cached: -1 }; }
    if ik == 0 || ok == 0 { return Usage { status: 0, input: 0, output: 0, cached: -1 }; }
    if ck == 0 { return Usage { status: 1, input: iv, output: ov, cached: -1 }; }
    return Usage { status: 1, input: iv, output: ov, cached: cv };
}

fn digit_run(bytes: &[u8], start: usize) -> Run {
    let mut end = start;
    let mut value = 0;
    while end < bytes.len() && bytes[end] >= 48 && bytes[end] <= 57 {
        let digit = bytes[end];
        value = value * 10 + i64::from(digit) - 48;
        if value > SAFE { value = SAFE; }
        end = end + 1;
    }
    return Run { end: end, value: value };
}

pub fn parse_version(text: &str) -> Option<Version> {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut at = 0;
    while at < n {
        let major = digit_run(bytes, at);
        if major.end == at {
            at = at + 1;
        } else {
            if major.end < n && bytes[major.end] == 46 {
                let second = major.end + 1;
                let minor = digit_run(bytes, second);
                if minor.end > second && minor.end < n && bytes[minor.end] == 46 {
                    let third = minor.end + 1;
                    let patch = digit_run(bytes, third);
                    if patch.end > third {
                        return Some(Version { major: major.value, minor: minor.value, patch: patch.value });
                    }
                }
            }
            at = major.end;
        }
    }
    return None;
}

pub fn version_older(version: Version, minimum: Version) -> bool {
    if version.major != minimum.major { return version.major < minimum.major; }
    if version.minor != minimum.minor { return version.minor < minimum.minor; }
    return version.patch < minimum.patch;
}

pub fn minimum_version() -> Version {
    return Version { major: 0, minor: 153, patch: 0 };
}
