use std::collections::HashMap;

pub fn remove_op() -> i64 { 0 }
pub fn build_op() -> i64 { 1 }
pub fn replace_op() -> i64 { 2 }
pub fn append_op() -> i64 { 3 }
pub fn insert_before_op() -> i64 { 4 }
pub fn none_code() -> i64 { 0 }
pub fn host_code() -> i64 { 1 }
pub fn act_code() -> i64 { 2 }
pub fn open_code() -> i64 { 3 }
pub fn open_act() -> i64 { 0 }

pub struct Plan { pub op: Vec<i64>, pub a: Vec<i64>, pub b: Vec<i64> }
pub struct Target { pub code: i64, pub row: i64 }

pub fn menu_should_close(owner_key: i64, owner_sig: i64, keys: &[i64], sigs: &[i64]) -> bool {
    let mut i = 0;
    while i < keys.len() {
        if keys[i] == owner_key && sigs[i] == owner_sig { return false; }
        i += 1;
    }
    true
}

fn link_at(links: &[i64], node: i64, end: i64) -> i64 {
    let link = links[node as usize];
    if link < 0 || link > end { return end; }
    link
}

fn detach(next: &mut [i64], prev: &mut [i64], attached: &mut [bool], node: i64, end: i64) {
    if !attached[node as usize] { return; }
    let before = link_at(prev, node, end);
    let after = link_at(next, node, end);
    next[before as usize] = after;
    prev[after as usize] = before;
    attached[node as usize] = false;
}

fn insert(next: &mut [i64], prev: &mut [i64], attached: &mut [bool], node: i64, at: i64, end: i64) {
    if node == at { return; }
    detach(next, prev, attached, node, end);
    let before = link_at(prev, at, end);
    next[before as usize] = node;
    prev[node as usize] = before;
    next[node as usize] = at;
    prev[at as usize] = node;
    attached[node as usize] = true;
}

pub fn sync_plan(old_keys: &[i64], old_sigs: &[i64], keys: &[i64], sigs: &[i64]) -> Plan {
    let n = old_keys.len() as i64;
    let m = keys.len() as i64;
    let end = n + m;
    let mut op = Vec::new();
    let mut a = Vec::new();
    let mut b = Vec::new();
    op.reserve((n + 3 * m) as usize);
    a.reserve((n + 3 * m) as usize);
    b.reserve((n + 3 * m) as usize);
    let mut existing = HashMap::new();
    let mut j = 0;
    while j < m {
        existing.insert(keys[j as usize], -1);
        j += 1;
    }
    // The sentinel's next and prev are the head and tail.
    let mut next = vec![end; (end + 1) as usize];
    let mut prev = vec![end; (end + 1) as usize];
    let mut attached = vec![false; (end + 1) as usize];
    let mut i = 0;
    while i < n {
        let key = old_keys[i as usize];
        if m > 0 && key >= 0 && existing.contains_key(&key) {
            existing.insert(key, i);
            insert(&mut next, &mut prev, &mut attached, i, end, end);
        } else {
            op.push(remove_op());
            a.push(i);
            b.push(-1);
        }
        i += 1;
    }
    let mut cursor = end;
    if n > 0 { cursor = link_at(&next, end, end); }
    j = 0;
    while j < m {
        let found = existing.get(&keys[j as usize]).copied().unwrap_or(-1);
        let mut element = n + j;
        if found >= 0 && found < n {
            if old_sigs[found as usize] != sigs[j as usize] {
                op.push(build_op());
                a.push(j);
                b.push(-1);
                op.push(replace_op());
                a.push(found);
                b.push(element);
                if attached[found as usize] {
                    let after = link_at(&next, found, end);
                    detach(&mut next, &mut prev, &mut attached, found, end);
                    insert(&mut next, &mut prev, &mut attached, element, after, end);
                }
                if cursor == found { cursor = element; }
            } else {
                element = found;
            }
        } else {
            op.push(build_op());
            a.push(j);
            b.push(-1);
        }
        if element == cursor {
            cursor = link_at(&next, element, end);
        } else if cursor != end && link_at(&next, cursor, end) == element {
            op.push(append_op());
            a.push(cursor);
            b.push(-1);
            insert(&mut next, &mut prev, &mut attached, cursor, end, end);
            cursor = link_at(&next, element, end);
        } else {
            let mut reference = cursor;
            if cursor == end { reference = -1; }
            op.push(insert_before_op());
            a.push(element);
            b.push(reference);
            insert(&mut next, &mut prev, &mut attached, element, cursor, end);
        }
        j += 1;
    }
    Plan { op, a, b }
}

fn has_control(row: i64, ends: &[i64], acts: &[i64], disabled: &[bool], act: i64, enabled_only: bool) -> bool {
    let mut start = 0;
    if row > 0 { start = ends[(row - 1) as usize]; }
    let end = ends[row as usize];
    if start < 0 || end < start || end > acts.len() as i64 { return false; }
    let mut i = start;
    while i < end {
        if acts[i as usize] == act && (!enabled_only || !disabled[i as usize]) { return true; }
        i += 1;
    }
    false
}

pub fn restore_target(focus_key: i64, still_focused: bool, focus_index: i64, wanted_act: i64,
                      row_keys: &[i64], row_ends: &[i64], act_ids: &[i64], disabled: &[bool]) -> Target {
    if focus_key < 0 || still_focused { return Target { code: none_code(), row: -1 }; }
    let n = row_keys.len() as i64;
    let mut i = 0;
    while i < n {
        if row_keys[i as usize] == focus_key {
            if wanted_act >= 0 && has_control(i, row_ends, act_ids, disabled, wanted_act, true) {
                return Target { code: act_code(), row: i };
            }
            if has_control(i, row_ends, act_ids, disabled, open_act(), false) {
                return Target { code: open_code(), row: i };
            }
            return Target { code: host_code(), row: -1 };
        }
        i += 1;
    }
    let mut start = focus_index;
    if start >= n { start = n - 1; }
    if start < -1 { start = -1; }
    i = start;
    while i >= 0 {
        if has_control(i, row_ends, act_ids, disabled, open_act(), false) {
            return Target { code: open_code(), row: i };
        }
        i -= 1;
    }
    i = start + 1;
    while i < n {
        if has_control(i, row_ends, act_ids, disabled, open_act(), false) {
            return Target { code: open_code(), row: i };
        }
        i += 1;
    }
    Target { code: host_code(), row: -1 }
}
