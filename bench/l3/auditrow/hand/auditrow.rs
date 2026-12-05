pub fn text_max() -> i64 { 200 }
pub fn list_max() -> i64 { 20 }
pub fn page_max() -> i64 { 200 }

fn letter(b: u8) -> bool {
    (65 <= b && b <= 90) || (97 <= b && b <= 122)
}

fn digit(b: u8) -> bool {
    48 <= b && b <= 57
}

pub fn id_ok(s: &str) -> bool {
    let n = s.len();
    if n == 0 || n > 120 { return false; }
    let mut i: usize = 0;
    while i < n {
        let b = s.as_bytes()[i];
        if !(letter(b) || digit(b) || b == 46 || b == 95 || b == 58 || b == 45) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn key_ok(s: &str) -> bool {
    let n = s.len();
    if n == 0 || n > 40 { return false; }
    if !letter(s.as_bytes()[0]) { return false; }
    let mut i: usize = 1;
    while i < n {
        let b = s.as_bytes()[i];
        if !(letter(b) || digit(b)) { return false; }
        i += 1;
    }
    true
}

pub fn text_cut(s: &str) -> i64 {
    let n = s.len();
    if n <= 200 { return n as i64; }
    let mut i: usize = 0;
    let mut units: i64 = 0;
    while i < n {
        let b = s.as_bytes()[i];
        let width: usize;
        let unit_count: i64;
        if b < 128 {
            width = 1;
            unit_count = 1;
        } else if b < 224 {
            width = 2;
            unit_count = 1;
        } else if b < 240 {
            width = 3;
            unit_count = 1;
        } else {
            width = 4;
            unit_count = 2;
        }
        if units + unit_count > 200 { return i as i64; }
        i += width;
        units += unit_count;
    }
    i as i64
}

pub fn value_code(kind: i64, finite: bool) -> i64 {
    if kind == 1 || kind == 2 { return 1; }
    if kind == 3 {
        if finite { return 1; }
        return 2;
    }
    if kind == 4 { return 3; }
    if kind == 5 { return 4; }
    0
}

pub fn actor_code(kind: i64, id_ok: bool, device_ok: bool, via_desktop: bool) -> i64 {
    if kind == 0 { return 0; }
    if kind == 1 && device_ok { return 1; }
    if kind == 2 && id_ok {
        if device_ok { return 3; }
        return 2;
    }
    if kind == 3 {
        if via_desktop { return 4; }
        return 5;
    }
    6
}

pub fn cutoff_of(retention_days: i64, now_ms: i64) -> i64 {
    now_ms - retention_days * 86400000
}

fn matches_at(s: &str, at: usize, pattern: &str) -> bool {
    let mut i: usize = 0;
    while i < pattern.len() {
        if s.as_bytes()[at + i] != pattern.as_bytes()[i] { return false; }
        i += 1;
    }
    true
}

fn civil_month_ms(year: i64, month: i64) -> i64 {
    // Date.UTC accepts a zero-based month beyond December.
    let mut y = year + month / 12;
    let m = month % 12;
    let march_month: i64;
    if m < 2 {
        y -= 1;
        march_month = m + 10;
    } else {
        march_month = m - 2;
    }
    let era = y / 400;
    let yoe = y % 400;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100
        + (153 * march_month + 2) / 5 - 719468;
    days * 86400000
}

pub fn month_expired(name: &str, source: i64, cutoff_ms: i64) -> bool {
    let n = name.len();
    let start: usize;
    let actual: i64;
    if n == 17 && matches_at(name, 0, "app-") {
        start = 4;
        actual = 1;
    } else if n == 18 && matches_at(name, 0, "door-") {
        start = 5;
        actual = 2;
    } else if n == 21 && matches_at(name, 0, "backend-") {
        start = 8;
        actual = 3;
    } else {
        return false;
    }
    if source != 0 && source != actual { return false; }
    if name.as_bytes()[start + 4] != 45 || !matches_at(name, start + 7, ".jsonl") {
        return false;
    }
    let mut year: i64 = 0;
    let mut i: usize = 0;
    while i < 4 {
        let b = name.as_bytes()[start + i];
        if !digit(b) { return false; }
        year = year * 10 + i64::from(b) - 48;
        i += 1;
    }
    let tens = name.as_bytes()[start + 5];
    let ones = name.as_bytes()[start + 6];
    if !digit(tens) || !digit(ones) { return false; }
    let month = (i64::from(tens) - 48) * 10 + i64::from(ones) - 48;
    if year < 100 { year += 1900; }
    civil_month_ms(year, month) <= cutoff_ms
}

fn descending(a: &str, b: &str) -> i64 {
    let mut i: usize = 0;
    while i < a.len() && i < b.len() {
        if a.as_bytes()[i] < b.as_bytes()[i] { return 1; }
        if a.as_bytes()[i] > b.as_bytes()[i] { return -1; }
        i += 1;
    }
    if a.len() < b.len() { return 1; }
    if a.len() > b.len() { return -1; }
    0
}

pub fn newer_first(a_at: &str, a_id: &str, b_at: &str, b_id: &str) -> i64 {
    let at_order = descending(a_at, b_at);
    if at_order != 0 { return at_order; }
    descending(a_id, b_id)
}

pub fn keep_event(
    already_seen: bool, at: &str, id: &str, cutoff: &str, before: &str,
    category: &str, want_category: &str, want_person: &str,
    target_person: &str, actor_person: &str,
) -> bool {
    if already_seen { return false; }
    if descending(at, cutoff) > 0 { return false; }
    if !before.is_empty() {
        let n = before.len();
        let mut split: usize = 0;
        while split < n && before.as_bytes()[split] != 124 {
            split += 1;
        }
        if split + 1 < n {
            if newer_first(at, id, &before[..split], &before[split + 1..]) <= 0 {
                return false;
            }
        } else if descending(at, &before[..split]) <= 0 {
            return false;
        }
    }
    if !want_category.is_empty() && category != want_category { return false; }
    if !want_person.is_empty() && target_person != want_person && actor_person != want_person {
        return false;
    }
    true
}

pub fn page_limit(has_limit: bool, limit: i64) -> i64 {
    if !has_limit { return 200; }
    if limit < 1 { return 1; }
    if limit > 200 { return 200; }
    limit
}

pub fn page_more(count: i64, limit: i64) -> bool {
    count > limit
}
