use std::collections::{HashMap, HashSet};

fn utf16_units(text: &str) -> i64 {
    let bytes = text.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
            if byte >= 240 { units += 1; }
        }
        i += 1;
    }
    units
}

pub fn row_units(url: &str, title: &str) -> i64 {
    utf16_units(url) + utf16_units(title) + 64
}

pub fn clip_title(title: &str) -> i64 {
    let bytes = title.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
            if byte >= 240 { units += 1; }
            if units > 300 { return i as i64; }
        }
        i += 1;
    }
    i as i64
}

pub fn keep_rows(units: &[i64], dropped: &[bool]) -> Vec<i64> {
    let mut out = Vec::with_capacity(units.len() + 1);
    out.push(0);
    let mut total = 0i64;
    let mut i = 0i64;
    while i < units.len() as i64 {
        if !dropped[i as usize] {
            total = total.wrapping_add(units[i as usize]);
            out.push(i);
        }
        i += 1;
    }
    out[0] = total;
    out
}

pub fn expire_count(ats: &[i64], cutoff: i64) -> i64 {
    let mut i = 0i64;
    while i < ats.len() as i64 && ats[i as usize] < cutoff { i += 1; }
    i
}

fn max_rows() -> i64 { 10_000 }
fn target_rows() -> i64 { 9_000 }
fn max_units() -> i64 { 8 * 1024 * 1024 }
fn target_units() -> i64 { 7 * 1024 * 1024 }

pub fn limit_drop(units: &[i64]) -> i64 {
    let n = units.len() as i64;
    if n == 0 { return 0; }
    let mut bytes = units[0];
    let mut i = 1i64;
    while i < n {
        bytes = bytes.wrapping_add(units[i as usize]);
        i += 1;
    }
    if n <= max_rows() && bytes <= max_units() { return 0; }
    let mut drop = 0;
    while drop < n {
        if n - drop <= target_rows() && bytes <= target_units() { return drop; }
        bytes = bytes.wrapping_add(units[drop as usize].wrapping_mul(-1));
        drop += 1;
    }
    drop
}

pub struct Replay {
    pub out: Vec<i64>,
    pub header: bool,
    pub file_lines: i64,
    pub need_rewrite: bool,
}

pub fn replay(kinds: &[i64], ok: &[bool], ids: &[String], ats: &[i64], cutoff: i64, ends_newline: bool) -> Replay {
    let n = kinds.len() as i64;
    let mut out = Vec::with_capacity(n as usize);
    let mut by_id: HashMap<&str, i64> = HashMap::new();
    let mut header = false;
    let mut damaged = !ends_newline;
    let mut stopped = false;
    let mut file_lines = 0;
    let mut kept = 0;
    let mut i = 0i64;
    while i < n {
        let kind = kinds[i as usize];
        let mut code = -2;
        if stopped {
            code = -3;
        } else if kind == 0 {
            damaged = true;
            code = -1;
        } else if !header {
            if kind == 1 {
                header = true;
            } else {
                stopped = true;
                code = -3;
            }
        } else {
            file_lines += 1;
            let id = ids[i as usize].as_str();
            if kind == 2 {
                if !ok[i as usize] || by_id.contains_key(id) || ats[i as usize] < cutoff {
                    damaged = true;
                    code = -1;
                } else {
                    by_id.insert(id, i);
                    kept += 1;
                    code = i;
                }
            } else if kind == 3 {
                if ok[i as usize] {
                    if let Some(&row) = by_id.get(id) {
                        out[row as usize] = i;
                    }
                }
            } else {
                damaged = true;
                code = -1;
            }
        }
        out.push(code);
        i += 1;
    }
    Replay { out, header, file_lines, need_rewrite: !header || damaged || file_lines > kept * 2 }
}

pub fn remove_by_ids(row_ids: &[String], wanted: &[String]) -> Vec<i64> {
    let mut set = HashSet::new();
    let mut i = 0i64;
    while i < wanted.len() as i64 {
        set.insert(wanted[i as usize].as_str());
        i += 1;
    }
    let mut out = Vec::new();
    i = 0;
    while i < row_ids.len() as i64 {
        if set.contains(row_ids[i as usize].as_str()) { out.push(i); }
        i += 1;
    }
    out
}

fn range_ms(range: i64) -> i64 {
    if range == 0 { return 3_600_000; }
    if range == 1 { return 86_400_000; }
    if range == 2 { return 604_800_000; }
    2_419_200_000
}

pub fn remove_by_range(whos: &[i64], ats: &[i64], who: i64, range: i64, now: i64) -> Vec<i64> {
    let mut from = i64::MIN;
    if range != 4 { from = now - range_ms(range); }
    let mut out = Vec::new();
    let mut i = 0i64;
    while i < ats.len() as i64 {
        if (who == 0 || whos[i as usize] == who) && ats[i as usize] >= from { out.push(i); }
        i += 1;
    }
    out
}

pub fn remove_outcome(broken: bool, selected: i64, need_rewrite: bool, buffered: bool) -> i64 {
    if broken {
        if selected == 0 { return 0; }
        return 1;
    }
    if selected == 0 {
        if !need_rewrite && !buffered { return 2; }
        return 3;
    }
    4
}
