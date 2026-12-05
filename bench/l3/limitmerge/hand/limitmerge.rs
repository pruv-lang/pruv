const DAY_MS: i64 = 86_400_000;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn digits(b: &[u8], at: usize, n: usize) -> Option<i64> {
    let mut v = 0;
    for &c in &b[at..at + n] {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i64;
    }
    Some(v)
}

fn iso_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let n = b.len();
    if ![10, 20, 24, 25, 29].contains(&n) || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (digits(b, 0, 4)?, digits(b, 5, 2)?, digits(b, 8, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d) * DAY_MS;
    if n == 10 {
        return Some(day);
    }
    if b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (h, mi, s) = (digits(b, 11, 2)?, digits(b, 14, 2)?, digits(b, 17, 2)?);
    if h > 24 || mi > 59 || s > 59 {
        return None;
    }
    let mut zone = 19;
    let mut f = 0;
    if n == 24 || n == 29 {
        if b[19] != b'.' {
            return None;
        }
        f = digits(b, 20, 3)?;
        zone = 23;
    }
    if h == 24 && (mi | s | f) != 0 {
        return None;
    }
    let off = if n == 20 || n == 24 {
        if b[zone] != b'Z' {
            return None;
        }
        0
    } else {
        let sign = match b[zone] { b'+' => 1, b'-' => -1, _ => return None };
        if b[zone + 3] != b':' {
            return None;
        }
        let (oh, om) = (digits(b, zone + 1, 2)?, digits(b, zone + 4, 2)?);
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3_600_000 + om * 60_000)
    };
    Some(day + h * 3_600_000 + mi * 60_000 + s * 1000 + f - off)
}

pub fn evidence_alive(checked_at: &str, minutes: Option<i64>, now: i64) -> bool {
    let (Some(m), Some(checked)) = (minutes, iso_parse(checked_at)) else { return false };
    match checked.checked_add(m.saturating_mul(60_000)) {
        Some(end) => end > now,
        None => m > 0,
    }
}

pub fn request_only_count() -> i64 {
    return 1;
}

pub fn request_only_id(k: i64) -> &'static str {
    if k == 0 {
        return "grok-free";
    }
    return "";
}

fn is_request_only(id: &str) -> bool {
    let mut k: i64 = 0;
    while k < request_only_count() {
        if id == request_only_id(k) {
            return true;
        }
        k = k + 1;
    }
    return false;
}

// BEGIN PORT
pub fn window_cap() -> i64 {
    return 12;
}

pub fn ready_code() -> i64 {
    return 0;
}

pub fn usage_limit_code() -> i64 {
    return 1;
}

pub fn safe_count_max() -> i64 {
    return 9007199254740991;
}

pub fn merged_len(n_in: i64, n_kept: i64) -> i64 {
    if n_in >= window_cap() {
        return window_cap();
    }
    if n_kept >= window_cap() - n_in {
        return window_cap();
    }
    return n_in + n_kept;
}

fn window_evidence(checked: &str, has_minutes: bool, minutes: i64, now: i64) -> bool {
    if has_minutes {
        return evidence_alive(checked, Some(minutes), now);
    }
    return false;
}

fn same_window(id: &str, scope: &str, other_id: &str, other_scope: &str) -> bool {
    return id == other_id && scope == other_scope;
}

pub fn merge_keep(in_ids: &[String], in_scopes: &[String], prev_ids: &[String],
    prev_scopes: &[String], prev_has_minutes: &[bool], prev_minutes: &[i64],
    prev_checked: &[String], full: bool, now: i64) -> Vec<i64>
{
    let mut kept = Vec::new();
    let capacity = window_cap() - merged_len(in_ids.len() as i64, 0);
    let mut i: usize = 0;
    while i < prev_ids.len() && (kept.len() as i64) < capacity {
        if !full || (is_request_only(&prev_ids[i])
            && window_evidence(&prev_checked[i], prev_has_minutes[i], prev_minutes[i], now)) {
            let mut j: usize = 0;
            while j < in_ids.len() {
                if same_window(&in_ids[j], &in_scopes[j], &prev_ids[i], &prev_scopes[i]) {
                    break;
                }
                j = j + 1;
            }
            if j == in_ids.len() {
                kept.push(i as i64);
            }
        }
        i = i + 1;
    }
    return kept;
}

pub fn has_request_only(ids: &[String]) -> bool {
    let mut i: usize = 0;
    while i < ids.len() {
        if is_request_only(&ids[i]) {
            return true;
        }
        i = i + 1;
    }
    return false;
}

pub fn without_request_only(ids: &[String]) -> Vec<i64> {
    let mut kept = Vec::new();
    let mut i: usize = 0;
    while i < ids.len() {
        if !is_request_only(&ids[i]) {
            kept.push(i as i64);
        }
        i = i + 1;
    }
    return kept;
}

pub fn released(state: i64, has_reset_at: bool, had_evidence: bool, merged_request_only: bool) -> bool {
    return state == usage_limit_code() && !has_reset_at && had_evidence && !merged_request_only;
}

pub fn queried_state(state: i64, has_reset_at: bool, in_ids: &[String], in_scopes: &[String],
    prev_ids: &[String], prev_scopes: &[String], prev_has_minutes: &[bool], prev_minutes: &[i64],
    prev_checked: &[String], now: i64) -> i64
{
    let kept = merge_keep(in_ids, in_scopes, prev_ids, prev_scopes, prev_has_minutes, prev_minutes, prev_checked, true, now);
    let mut merged_request_only = kept.len() as i64 > 0;
    let mut i: usize = 0;
    while i < in_ids.len() && (i as i64) < window_cap() && !merged_request_only {
        if is_request_only(&in_ids[i]) {
            merged_request_only = true;
        }
        i = i + 1;
    }
    if released(state, has_reset_at, has_request_only(prev_ids), merged_request_only) {
        return ready_code();
    }
    return state;
}

pub fn has_live_limit_evidence(ids: &[String], used_full: &[bool], has_minutes: &[bool],
    minutes: &[i64], checked: &[String], now: i64) -> bool
{
    let mut i: usize = 0;
    while i < ids.len() {
        if is_request_only(&ids[i]) && used_full[i]
            && window_evidence(&checked[i], has_minutes[i], minutes[i], now) {
            return true;
        }
        i = i + 1;
    }
    return false;
}

pub fn state_with_evidence(state: i64, ids: &[String], used_full: &[bool], has_minutes: &[bool],
    minutes: &[i64], checked: &[String], prev_ids: &[String], prev_used_full: &[bool],
    prev_has_minutes: &[bool], prev_minutes: &[i64], prev_checked: &[String], now: i64) -> i64
{
    if state == ready_code() && (has_live_limit_evidence(ids, used_full, has_minutes, minutes, checked, now)
        || has_live_limit_evidence(prev_ids, prev_used_full, prev_has_minutes, prev_minutes, prev_checked, now)) {
        return usage_limit_code();
    }
    return state;
}

pub fn reset_count_ok(is_int: bool, count: i64) -> bool {
    return is_int && 0 <= count && count <= safe_count_max();
}

pub fn usable_credit(status: &str, reset_type: &str, at_is_int: bool, at: i64) -> bool {
    return status == "available" && reset_type == "codexRateLimits" && at > 0 && reset_count_ok(at_is_int, at);
}

pub fn reset_credits_earliest(statuses: &[String], reset_types: &[String], at_is_int: &[bool],
    ats: &[i64]) -> i64
{
    let mut earliest: i64 = 0;
    let mut i: usize = 0;
    while i < statuses.len() {
        if usable_credit(&statuses[i], &reset_types[i], at_is_int[i], ats[i])
            && (earliest == 0 || ats[i] < earliest) {
            earliest = ats[i];
        }
        i = i + 1;
    }
    return earliest;
}
