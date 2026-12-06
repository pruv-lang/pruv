use std::collections::HashSet;

pub fn digit(c: u8) -> bool { (48..=57).contains(&c) }
pub fn lower_hex(c: u8) -> bool { digit(c) || (97..=102).contains(&c) }
pub fn id_byte(i: usize, c: u8) -> bool {
    if matches!(i, 8 | 13 | 18 | 23) { return c == 45; }
    lower_hex(c) || (65..=70).contains(&c)
}
pub fn id_ok(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i,c)| id_byte(i,c))
}
pub fn utf16_fits(s: &str, max: i64) -> bool {
    let Ok(max) = usize::try_from(max) else { return false; };
    if s.len() <= max { return true; }
    let mut units = 0;
    for c in s.bytes() {
        let width = if (128..192).contains(&c) { 0 } else if c >= 240 { 2 } else { 1 };
        if width > max - units { return false; }
        units += width;
    }
    true
}
pub fn has_control(s: &str) -> bool {
    let b = s.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        if c < 32 || c == 127 { return true; }
        if c == 194 && matches!(b.get(i + 1), Some(128..=159)) { return true; }
        if c == 226 && matches!(b.get(i + 1..i + 3), Some([128, 168 | 169])) { return true; }
    }
    false
}
fn space_width(b: &[u8]) -> usize {
    match b {
        [9..=13 | 32, ..] => 1,
        [194, 160, ..] => 2,
        [225,154,128,..] | [226,128,128..=138 | 168 | 169 | 175,..]
        | [226,129,159,..] | [227,128,128,..] | [239,187,191,..] => 3,
        _ => 0,
    }
}
pub fn trim_lo(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut lo = 0;
    while lo < b.len() {
        let w = space_width(&b[lo..]);
        if w == 0 { break; }
        lo += w;
    }
    lo.try_into().unwrap()
}
pub fn trim_hi(s: &str, lo: i64) -> i64 {
    let b = s.as_bytes();
    let lo = usize::try_from(lo).unwrap();
    let mut hi = b.len();
    while hi > lo {
        if hi-lo >= 3 && space_width(&b[hi-3..hi]) == 3 { hi -= 3; }
        else if hi-lo >= 2 && space_width(&b[hi-2..hi]) == 2 { hi -= 2; }
        else if space_width(&b[hi-1..hi]) == 1 { hi -= 1; }
        else { break; }
    }
    hi.try_into().unwrap()
}
pub fn name_code(raw: &str, trimmed: &str) -> i64 {
    if has_control(raw) || trimmed.is_empty() || !utf16_fits(trimmed, 40) { 2 } else { 1 }
}
pub fn state_code(s: &str) -> i64 {
    match s { "attention" => 1, "running" => 2, "unread" => 3, "failed" => 4, _ => 0 }
}
pub fn activity_code(s: &str) -> i64 {
    match s { "today" => 1, "7d" => 2, "30d" => 3, _ => 0 }
}
pub fn group_id_code(s: &str) -> i64 {
    if s == "none" { 0 } else if id_ok(s) { 1 } else { -1 }
}
pub fn dedupe_states(codes: &[i64]) -> Vec<i64> {
    let mut seen = [false; 4];
    let mut out = Vec::new();
    for &code in codes {
        if (1..=4).contains(&code) {
            let slot = usize::try_from(code - 1).unwrap();
            if !seen[slot] {
                seen[slot] = true;
                out.push(code);
            }
        }
    }
    out
}
pub fn dedupe_ids(ids: &[String]) -> Vec<i64> {
    if ids.is_empty() { return Vec::new(); }
    let mut seen = HashSet::new();
    seen.insert(ids[0].as_str());
    let mut out = vec![0];
    for (i,id) in ids.iter().enumerate().skip(1) {
        if seen.insert(id.as_str()) { out.push(i.try_into().unwrap()); }
    }
    out
}
pub fn rule_verdict(object: bool, states: bool, activity: bool, ids: bool) -> bool {
    object && states && activity && ids
}
pub fn create_group_verdict(name: i64, project: bool) -> i64 { if project { name } else { 0 } }
pub fn update_group_verdict(group: bool, present: bool, name: i64, move_code: i64) -> i64 {
    if !group || (present && name == 0) || !(-1..=1).contains(&move_code) { return 0; }
    if present { return name; }
    if move_code == 0 { return 3; }
    1
}
pub fn delete_group_verdict(group: bool) -> i64 { i64::from(group) }
pub fn set_group_verdict(project: bool, key: bool, group: i64) -> i64 {
    i64::from(project && key && matches!(group, 1 | 2))
}
pub fn create_filter_verdict(name: i64, rule: bool) -> i64 { if rule { name } else { 0 } }
pub fn update_filter_verdict(filter: bool, present: bool, name: i64, rule_present: bool, rule: bool) -> i64 {
    if !filter || (rule_present && !rule) { return 0; }
    if present { return name; }
    if !rule_present { return 4; }
    1
}
pub fn delete_filter_verdict(filter: bool) -> i64 { i64::from(filter) }
