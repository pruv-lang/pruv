use std::collections::HashMap;

fn own(text: &str) -> String {
    text.to_owned()
}

fn slot(slots: &HashMap<String, i64>, key: &str, size: i64) -> i64 {
    match slots.get(key).copied() {
        Some(index) => {
            if 0 <= index && index < size { return index; }
        }
        None => {}
    }
    -1
}

pub fn stats(
    session_ids: &[String], home_ids: &[String], temporary: &[bool], busy: &[bool],
    unread: &[bool], failed: &[bool], updated: &[i64], updated_ok: &[bool],
    att_sessions: &[String], att_is_result: &[bool], project_ids: &[String],
    created: &[i64], created_ok: &[bool],
) -> Vec<i64> {
    let n = session_ids.len();
    let a = att_sessions.len();
    let p = project_ids.len();
    let mut rows = Vec::new();
    if n != home_ids.len() || n != temporary.len() || n != busy.len()
        || n != unread.len() || n != failed.len() || n != updated.len()
        || n != updated_ok.len() || a != att_is_result.len()
        || p != created.len() || p != created_ok.len()
    {
        return rows;
    }
    let cap = n + p;
    let mut key = vec![0i64; cap];
    let mut count = vec![0i64; cap];
    let mut attention = vec![0i64; cap];
    let mut running = vec![0i64; cap];
    let mut unread_count = vec![0i64; cap];
    let mut failed_count = vec![0i64; cap];
    let mut last = vec![0i64; cap];
    let mut slots = HashMap::new();
    let mut homes = HashMap::new();
    let mut size: i64 = 0;
    let mut i = 0;
    while i < n {
        if !temporary[i] {
            let mut index = slot(&slots, &home_ids[i], size);
            if index < 0 {
                index = size;
                slots.insert(own(&home_ids[i]), index);
                key[index as usize] = i as i64;
                count[index as usize] = 0;
                attention[index as usize] = 0;
                running[index as usize] = 0;
                unread_count[index as usize] = 0;
                failed_count[index as usize] = 0;
                last[index as usize] = 0;
                size += 1;
            }
            homes.insert(own(&session_ids[i]), index);
            let k = index as usize;
            if count[k] < 1000000000 { count[k] += 1; }
            if busy[i] && running[k] < 1000000000 { running[k] += 1; }
            if unread[i] && unread_count[k] < 1000000000 { unread_count[k] += 1; }
            if failed[i] && failed_count[k] < 1000000000 { failed_count[k] += 1; }
            if updated_ok[i] && updated[i] > last[k] { last[k] = updated[i]; }
        }
        i += 1;
    }
    let mut j = 0;
    while j < a {
        if !att_is_result[j] {
            let index = slot(&homes, &att_sessions[j], size);
            if index >= 0 {
                let k = index as usize;
                if attention[k] < 1000000000 { attention[k] += 1; }
            }
        }
        j += 1;
    }
    let mut q = 0;
    while q < p {
        let mut index = slot(&slots, &project_ids[q], size);
        if index < 0 {
            index = size;
            slots.insert(own(&project_ids[q]), index);
            key[index as usize] = (n + q) as i64;
            count[index as usize] = 0;
            attention[index as usize] = 0;
            running[index as usize] = 0;
            unread_count[index as usize] = 0;
            failed_count[index as usize] = 0;
            last[index as usize] = 0;
            size += 1;
        }
        let k = index as usize;
        if count[k] == 0 {
            last[k] = 0;
            if created_ok[q] { last[k] = created[q]; }
        }
        q += 1;
    }
    let mut s: usize = 0;
    while s < size as usize {
        rows.push(key[s]);
        rows.push(count[s]);
        rows.push(attention[s]);
        rows.push(running[s]);
        rows.push(unread_count[s]);
        rows.push(failed_count[s]);
        rows.push(last[s]);
        s += 1;
    }
    rows
}

pub fn group_code(has_group: bool, known: bool) -> i64 {
    if has_group && known { return 1; }
    0
}

pub fn rule_empty(n_states: i64, activity: i64, n_groups: i64) -> bool {
    n_states == 0 && activity == 0 && n_groups == 0
}

fn keep(group: &str, group_ids: &HashMap<String, bool>) -> bool {
    group == "none" || group_ids.contains_key(group)
}

pub fn kept_groups(rule_groups: &[String], group_ids: &HashMap<String, bool>) -> Vec<i64> {
    let mut out = Vec::new();
    out.reserve(rule_groups.len());
    let mut i = 0;
    while i < rule_groups.len() {
        if keep(&rule_groups[i], group_ids) { out.push(i as i64); }
        i += 1;
    }
    out
}

pub fn since(activity: i64, now: i64, day_start: i64) -> i64 {
    if activity == 0 { return 0; }
    if activity == 1 { return day_start; }
    if activity == 2 { return now - 604800000; }
    now - 2592000000
}

fn listed(rule_groups: &[String], group: &str) -> bool {
    let mut i = 0;
    while i < rule_groups.len() {
        if rule_groups[i] == group { return true; }
        i += 1;
    }
    false
}

pub fn group_listed(rule_groups: &[String], project_group: &str, has_group: bool, known: bool) -> bool {
    if group_code(has_group, known) == 0 { return listed(rule_groups, "none"); }
    listed(rule_groups, project_group)
}

pub fn matches(states: &[i64], has_stat: bool, attention: i64, running: i64, unread: i64,
               failed: i64, activity: i64, last_active: i64, now: i64, day_start: i64,
               n_groups: i64, group_hit: bool) -> bool {
    if !states.is_empty() {
        if !has_stat { return false; }
        let mut hit = false;
        let mut i = 0;
        while i < states.len() && !hit {
            let state = states[i];
            if state == 0 { hit = attention > 0; }
            else if state == 1 { hit = running > 0; }
            else if state == 2 { hit = unread > 0; }
            else { hit = failed > 0; }
            i += 1;
        }
        if !hit { return false; }
    }
    if activity != 0 {
        let cutoff = since(activity, now, day_start);
        let mut at = 0;
        if has_stat { at = last_active; }
        if at < cutoff { return false; }
    }
    if n_groups != 0 && !group_hit { return false; }
    true
}
