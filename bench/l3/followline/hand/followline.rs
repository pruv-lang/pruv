use std::collections::{HashMap, HashSet};

pub fn first_attempt() -> i64 { 1 }
pub fn followup_limit() -> i64 { 2 }
pub fn short_id_chars() -> i64 { 8 }

fn ascii_space(b: u8) -> bool { b == 32 || (9 <= b && b <= 13) }

fn matches_range(value: &str, reference: &str, start: usize, end: usize, exact: bool) -> bool {
    let width = end - start;
    if value.len() < width || (exact && value.len() != width) { return false; }
    let mut j = 0;
    while j < width {
        if value.as_bytes()[j] != reference.as_bytes()[start + j] { return false; }
        j += 1;
    }
    true
}

fn find_id(ids: &[String], wanted: &str) -> i64 {
    let mut i = 0;
    while i < ids.len() {
        let entry: &str = &ids[i];
        if entry == wanted { return i as i64; }
        i += 1;
    }
    -1
}

pub fn resolve(ids: &[String], reference: &str) -> i64 {
    let mut start = 0;
    let mut end = reference.len();
    while start < end && ascii_space(reference.as_bytes()[start]) { start += 1; }
    while start < end && ascii_space(reference.as_bytes()[end - 1]) { end -= 1; }
    if start == end { return -1; }
    let mut i = 0;
    while i < ids.len() {
        if matches_range(&ids[i], reference, start, end, true) { return i as i64; }
        i += 1;
    }
    let mut units = 0;
    let mut j = start;
    while j < end {
        let b = reference.as_bytes()[j];
        if b < 128 || b >= 192 { units += 1; }
        if b >= 240 { units += 1; }
        j += 1;
    }
    if units != short_id_chars() { return -1; }
    let mut found = -1;
    i = 0;
    while i < ids.len() {
        if matches_range(&ids[i], reference, start, end, false) {
            if found >= 0 { return -1; }
            found = i as i64;
        }
        i += 1;
    }
    found
}

fn origin_of<'a>(id: &'a str, retry_of: &'a str, has_retry: bool) -> &'a str {
    if has_retry { return retry_of; }
    id
}

pub fn next_attempt(ids: &[String], retry_of: &[String], has_retry: &[bool], attempts: &[i64], prior: i64) -> i64 {
    let origin = origin_of(&ids[prior as usize], &retry_of[prior as usize], has_retry[prior as usize]);
    let mut top = first_attempt();
    let mut i = 0;
    while i < ids.len() {
        if origin_of(&ids[i], &retry_of[i], has_retry[i]) == origin && attempts[i] > top {
            top = attempts[i];
        }
        i += 1;
    }
    top + 1
}

fn pair(a: i64, b: i64) -> Vec<i64> {
    let mut out = Vec::new();
    out.push(a);
    out.push(b);
    out
}

pub fn retry_lineage(ids: &[String], retry_of: &[String], has_retry: &[bool], attempts: &[i64], earlier: &str, has_earlier: bool) -> Vec<i64> {
    if !has_earlier { return pair(-1, 0); }
    let i = find_id(ids, earlier);
    if i < 0 { return pair(-1, 0); }
    pair(i, next_attempt(ids, retry_of, has_retry, attempts, i))
}

fn owned_key(text: &str) -> String { text.to_owned() }

pub fn superseded(ids: &[String], retry_of: &[String], has_retry: &[bool], followup_of: &[String], has_followup: &[bool], attempts: &[i64]) -> Vec<bool> {
    let mut done: HashSet<String> = HashSet::new();
    let mut top: HashMap<String, i64> = HashMap::new();
    let mut i = 0;
    while i < ids.len() {
        if has_followup[i] { done.insert(owned_key(&followup_of[i])); }
        let origin = origin_of(&ids[i], &retry_of[i], has_retry[i]);
        let mut previous = 0;
        if let Some(value) = top.get(origin) { previous = *value; }
        if attempts[i] > previous { previous = attempts[i]; }
        top.insert(owned_key(origin), previous);
        i += 1;
    }
    i = 0;
    while i < ids.len() {
        let origin = origin_of(&ids[i], &retry_of[i], has_retry[i]);
        let mut previous = 0;
        if let Some(value) = top.get(origin) { previous = *value; }
        if previous > attempts[i] { done.insert(owned_key(&ids[i])); }
        i += 1;
    }
    let mut flags = Vec::new();
    i = 0;
    while i < ids.len() {
        flags.push(done.contains(ids[i].as_str()));
        i += 1;
    }
    flags
}

fn latest_with_flags(ids: &[String], retry_of: &[String], has_retry: &[bool], followup_of: &[String], has_followup: &[bool], attempts: &[i64], flags: &[bool], item: i64) -> i64 {
    let mut latest = item as usize;
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(owned_key(&ids[latest]));
    // `seen` already ends the walk within ids.len() steps; mirrors the Pruv bound.
    let mut steps = 0;
    while steps < ids.len() && flags[latest] {
        let id: &str = &ids[latest];
        let origin = origin_of(&ids[latest], &retry_of[latest], has_retry[latest]);
        let mut next = -1;
        let mut i = 0;
        while i < ids.len() {
            let other: &str = &followup_of[i];
            if !seen.contains(ids[i].as_str()) &&
                ((has_followup[i] && other == id) ||
                 (origin_of(&ids[i], &retry_of[i], has_retry[i]) == origin && attempts[i] > attempts[latest])) {
                next = i as i64;
                break;
            }
            i += 1;
        }
        if next < 0 { return latest as i64; }
        latest = next as usize;
        seen.insert(owned_key(&ids[latest]));
        steps += 1;
    }
    latest as i64
}

pub fn latest(ids: &[String], retry_of: &[String], has_retry: &[bool], followup_of: &[String], has_followup: &[bool], attempts: &[i64], item: i64) -> i64 {
    let flags = superseded(ids, retry_of, has_retry, followup_of, has_followup, attempts);
    latest_with_flags(ids, retry_of, has_retry, followup_of, has_followup, attempts, &flags, item)
}

pub fn kept_reap_failed(reap_failed: &[bool], has_place: &[bool]) -> bool {
    let mut i = 0;
    while i < reap_failed.len() {
        if reap_failed[i] && has_place[i] { return true; }
        i += 1;
    }
    false
}

pub fn refusal(mode: i64, superseded: bool, status: i64, applying: bool, unknown_cleared: bool, has_changed: bool, has_outcome: bool, reap_failed: &[bool], has_place: &[bool], followup_count: i64) -> i64 {
    if mode == 2 { return 3; }
    if superseded { return 4; }
    if status == 0 || applying || (status == 6 && !unknown_cleared) { return 5; }
    if mode == 3 && ((has_changed && !has_outcome) || kept_reap_failed(reap_failed, has_place)) { return 6; }
    if followup_count >= followup_limit() { return 7; }
    0
}

pub fn refusal_at(ids: &[String], retry_of: &[String], has_retry: &[bool], followup_of: &[String], has_followup: &[bool], attempts: &[i64], item: i64, mode: i64, status: i64, applying: bool, unknown_cleared: bool, has_changed: bool, has_outcome: bool, reap_failed: &[bool], has_place: &[bool], count: i64) -> Vec<i64> {
    if mode == 2 { return pair(3, -1); }
    let flags = superseded(ids, retry_of, has_retry, followup_of, has_followup, attempts);
    if flags[item as usize] {
        return pair(4, latest_with_flags(ids, retry_of, has_retry, followup_of, has_followup, attempts, &flags, item));
    }
    pair(refusal(mode, false, status, applying, unknown_cleared, has_changed, has_outcome, reap_failed, has_place, count), -1)
}

pub fn followup_count_next(has_count: bool, count: i64) -> i64 {
    if has_count { return count + 1; }
    1
}

pub fn unknown_cleared(mode: i64, released_at: &str, process: i64) -> bool {
    mode == 3 || !released_at.is_empty() || process == 2
}

pub fn base_candidate(mode: i64, outcome: i64, applied_id: &str, attempt_ids: &[String]) -> Vec<i64> {
    if mode != 3 { return pair(-1, 0); }
    if outcome == 1 {
        let chosen = find_id(attempt_ids, applied_id);
        if chosen >= 0 { return pair(chosen, 1); }
    }
    if attempt_ids.is_empty() { return pair(-1, 0); }
    pair(0, 0)
}

pub fn retry_unknown_refusal(mode: i64, released_at: &str, process: i64) -> i64 {
    if unknown_cleared(mode, released_at, process) { return 0; }
    if mode == 2 {
        if process == 1 { return 1; }
        return 2;
    }
    if process == 1 { return 3; }
    4
}

pub fn retry_reap_refusal(mode: i64, reap_failed: &[bool], has_place: &[bool]) -> bool {
    mode == 3 && kept_reap_failed(reap_failed, has_place)
}

pub fn remaining_followups(mode: i64, has_count: bool, count: i64) -> i64 {
    if mode == 2 { return 0; }
    let mut used = 0;
    if has_count { used = count; }
    if used >= followup_limit() { return 0; }
    followup_limit() - used
}
