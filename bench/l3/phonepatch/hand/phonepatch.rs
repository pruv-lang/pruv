use std::collections::{HashMap, HashSet};

pub struct TurnsPlan {
    pub removed: bool,
    pub new_at: Vec<i64>,
    pub base_at: Vec<i64>,
}

pub struct TurnPatchPlan {
    pub whole: bool,
    pub fields: Vec<i64>,
    pub activity: Vec<i64>,
}

pub fn header_key(key: &str) -> bool {
    key != "turns" && key != "olderTurnIds" && key != "draft" && key != "queue" && key != "rev"
}

pub fn window_start(turn_ids: &[String], first: &str, base_len: i64) -> i64 {
    let mut i = 0;
    while !first.is_empty() && i < turn_ids.len() {
        if turn_ids[i] == first { return i as i64; }
        i += 1;
    }
    let width = 10.max(base_len);
    (turn_ids.len() as i64 - width).max(0)
}

fn index(keys: &[String]) -> HashMap<&str, i64> {
    let mut positions = HashMap::new();
    let mut i = 0;
    while i < keys.len() {
        positions.insert(keys[i].as_str(), i as i64);
        i += 1;
    }
    positions
}

fn key_set(keys: &[String]) -> HashSet<&str> {
    let mut seen = HashSet::new();
    let mut i = 0;
    while i < keys.len() {
        seen.insert(keys[i].as_str());
        i += 1;
    }
    seen
}

fn text_differs(text: &str, texts: &[String], at: i64) -> bool {
    if at >= 0 && at < texts.len() as i64 { return text != texts[at as usize]; }
    !text.is_empty()
}

pub fn header_changes(
    base_keys: &[String], base_texts: &[String], new_keys: &[String], new_texts: &[String],
) -> Vec<i64> {
    let base = key_set(base_keys);
    let next = index(new_keys);
    let mut changes = Vec::new();
    let mut i = 0;
    while i < base_keys.len() {
        let key = base_keys[i].as_str();
        if header_key(key) {
            let at = next.get(key).copied().unwrap_or(-1);
            if text_differs(&base_texts[i], new_texts, at) { changes.push(i as i64); }
        }
        i += 1;
    }
    let mut j = 0;
    while j < new_keys.len() {
        let key = new_keys[j].as_str();
        if header_key(key) && !base.contains(key) && !new_texts[j].is_empty() {
            changes.push((base_keys.len() + j) as i64);
        }
        j += 1;
    }
    changes
}

fn has_removal(old: &[String], next: &HashSet<&str>) -> bool {
    let mut i = 0;
    while i < old.len() {
        if !next.contains(old[i].as_str()) { return true; }
        i += 1;
    }
    false
}

pub fn turns_plan(
    base_ids: &[String], base_texts: &[String], new_ids: &[String], new_texts: &[String],
) -> TurnsPlan {
    let base = index(base_ids);
    let next = key_set(new_ids);
    let removed = has_removal(base_ids, &next);
    let mut new_at = Vec::new();
    let mut base_at = Vec::new();
    let mut i = 0;
    while i < new_ids.len() {
        let at = base.get(new_ids[i].as_str()).copied().unwrap_or(-1);
        if at < 0 || text_differs(&new_texts[i], base_texts, at) {
            new_at.push(i as i64);
            base_at.push(at);
        }
        i += 1;
    }
    TurnsPlan { removed, new_at, base_at }
}

fn same_texts(old: &[String], new: &[String]) -> bool {
    if old.len() != new.len() { return false; }
    let mut i = 0;
    while i < old.len() {
        if old[i] != new[i] { return false; }
        i += 1;
    }
    true
}

pub fn turn_patch_plan(
    before_keys: &[String], after_keys: &[String], before_texts: &[String], after_texts: &[String],
    old_act_ids: &[String], old_act_texts: &[String], new_act_ids: &[String], new_act_texts: &[String],
) -> TurnPatchPlan {
    let after = key_set(after_keys);
    if has_removal(before_keys, &after) {
        return TurnPatchPlan { whole: true, fields: Vec::new(), activity: Vec::new() };
    }
    let mut activity = Vec::new();
    if !same_texts(old_act_texts, new_act_texts) {
        let old = index(old_act_ids);
        let next = key_set(new_act_ids);
        if has_removal(old_act_ids, &next) {
            return TurnPatchPlan { whole: true, fields: Vec::new(), activity };
        }
        let mut i = 0;
        while i < new_act_ids.len() {
            let at = old.get(new_act_ids[i].as_str()).copied().unwrap_or(-1);
            if at < 0 || text_differs(&new_act_texts[i], old_act_texts, at) {
                activity.push(i as i64);
            }
            i += 1;
        }
    }
    let before = index(before_keys);
    let mut fields = Vec::new();
    let mut i = 0;
    while i < after_keys.len() {
        let key = after_keys[i].as_str();
        if key != "reply" && key != "activity" {
            let at = before.get(key).copied().unwrap_or(-1);
            if text_differs(&after_texts[i], before_texts, at) {
                fields.push(i as i64);
            }
        }
        i += 1;
    }
    TurnPatchPlan { whole: false, fields, activity }
}

pub fn reply_delta(old: &str, new: &str) -> i64 {
    let a = old.as_bytes();
    let b = new.as_bytes();
    if a.len() > b.len() { return -2; }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] { return -2; }
        i += 1;
    }
    if a.len() == b.len() { return -1; }
    a.len() as i64
}

fn bit(on: bool, value: i64) -> i64 {
    if on { return value; }
    0
}

pub fn changed_parts(
    row: &str, base_row: &str, draft: &str, base_draft: &str, queue: &str, base_queue: &str,
    older: &str, base_older: &str, header_count: i64, turn_count: i64, removed: bool,
) -> i64 {
    bit(row != base_row, 1) + bit(header_count > 0, 2)
        + bit(draft != base_draft, 4) + bit(queue != base_queue, 8)
        + bit(older != base_older, 16) + bit(turn_count > 0, 32) + bit(removed, 64)
}
