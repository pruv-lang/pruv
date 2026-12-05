use std::collections::{HashMap, HashSet};

pub fn task_preview_chars() -> i64 { 300 }

// Copied unchanged from dqpreds.
pub fn delivery_pending(canceled: bool, delivered: bool, corrected: bool, correction_delivered: bool) -> bool {
    if canceled {
        return false;
    }
    !delivered || (corrected && !correction_delivered)
}

fn id_set(ids: &[String]) -> HashSet<&str> {
    let mut set = HashSet::new();
    let mut i = 0;
    while i < ids.len() {
        set.insert(ids[i].as_str());
        i += 1;
    }
    set
}

pub fn movable_mask(reply: &str, partial: &str) -> i64 {
    let mut mask = 0;
    if !reply.is_empty() { mask += 1; }
    if !partial.is_empty() { mask += 2; }
    mask
}

fn movable_in(status: i64, flags: i64, id: &str, delivered: &str, correction: &str,
              delegations: &HashSet<&str>, turns: &HashSet<&str>) -> bool {
    if status == 0 || status == 6 ||
        delivery_pending(flags & 1 != 0, !delivered.is_empty(), flags & 2 != 0, flags & 4 != 0) ||
        flags & 8 != 0 { return false; }
    if delegations.contains(id) { return false; }
    if !delivered.is_empty() && turns.contains(delivered) { return false; }
    if !correction.is_empty() && turns.contains(correction) { return false; }
    true
}

pub fn movable(status: i64, flags: i64, id: &str, delivered: &str, correction: &str,
               running_delegations: &[String], running_turns: &[String]) -> bool {
    let delegations = id_set(running_delegations);
    let turns = id_set(running_turns);
    movable_in(status, flags, id, delivered, correction, &delegations, &turns)
}

fn utf16_end(task: &str, limit: i64) -> i64 {
    let bytes = task.as_bytes();
    let mut units = 0;
    let mut i: usize = 0;
    while i < bytes.len() {
        let byte: u8 = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
            if byte >= 240 { units += 1; }
            if units > limit { return i as i64; }
        }
        i += 1;
    }
    i as i64
}

fn utf16_over(task: &str, limit: i64) -> bool {
    utf16_end(task, limit) < task.len() as i64
}

pub fn task_preview_end(task: &str) -> i64 {
    utf16_end(task, task_preview_chars())
}

pub fn running_turn_rows(turn_ids: &[String], except: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut i = 0;
    while i < turn_ids.len() {
        let id = turn_ids[i].as_str();
        if !id.is_empty() && id != except {
            let fresh = seen.insert(id);
            if fresh { out.push(i as i64); }
        }
        i += 1;
    }
    out
}

fn row_of(map: &HashMap<&str, i64>, id: &str, n: i64) -> i64 {
    if let Some(&row) = map.get(id) {
        if 0 <= row && row < n { return row; }
    }
    -1
}

pub fn keep_delegation_rows(session_ids: &[String], ends: &[i64], delegation_ids: &[String]) -> Vec<i64> {
    let mut last = HashMap::new();
    let mut i = 0;
    while i < session_ids.len() {
        last.insert(session_ids[i].as_str(), i as i64);
        i += 1;
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    i = 0;
    while i < session_ids.len() {
        let id = session_ids[i].as_str();
        let row = row_of(&last, id, session_ids.len() as i64);
        if row >= 0 {
            let fresh = seen.insert(id);
            if fresh {
                let start = ends[row as usize];
                let stop = ends[row as usize + 1];
                let mut ids = HashSet::new();
                let mut rows = Vec::new();
                if 0 <= start && start <= stop && stop <= delegation_ids.len() as i64 {
                    let mut j = start;
                    while j < stop {
                        let fresh = ids.insert(delegation_ids[j as usize].as_str());
                        if fresh { rows.push(j); }
                        j += 1;
                    }
                }
                out.push(i as i64);
                out.push(rows.len() as i64);
                let mut j = 0;
                while j < rows.len() {
                    out.push(rows[j]);
                    j += 1;
                }
            }
        }
        i += 1;
    }
    out
}

pub fn pick(temporary: bool, storage_error: bool, status: &[i64], flags: &[i64], ids: &[String],
            delivered: &[String], correction: &[String], result_text: &[String], partial: &[String],
            activity: &[i64], att_off: &[i64], att_reply: &[String], att_partial: &[String],
            task: &[String], running_delegations: &[String], running_turns: &[String]) -> Vec<i64> {
    let mut out = Vec::new();
    if temporary || storage_error { return out; }
    let delegations = id_set(running_delegations);
    let turns = id_set(running_turns);
    let mut i = 0;
    while i < ids.len() {
        let mut mask = 0;
        if movable_in(status[i], flags[i], &ids[i], &delivered[i], &correction[i], &delegations, &turns) {
            if !result_text[i].is_empty() { mask += 1; }
            if !partial[i].is_empty() { mask += 2; }
            if activity[i] > 0 { mask += 4; }
            let start = att_off[i];
            let stop = att_off[i + 1];
            if 0 <= start && start <= stop && stop <= att_reply.len() as i64 {
                let mut j = start;
                while j < stop {
                    if movable_mask(&att_reply[j as usize], &att_partial[j as usize]) != 0 {
                        mask += 8;
                        break;
                    }
                    j += 1;
                }
            }
            if flags[i] & 16 == 0 && utf16_over(&task[i], task_preview_chars()) { mask += 16; }
        }
        out.push(mask);
        i += 1;
    }
    out
}

pub fn read_before(mask: i64, has_archived: bool) -> bool {
    has_archived && mask & 15 != 0
}

fn source(before: i64, texts: i64, bit: i64) -> i64 {
    if texts & bit != 0 { return 2; }
    if before & bit != 0 { return 1; }
    0
}

pub fn merge_mask(before_fields: i64, before_att_ids: &[String], before_att_mask: &[i64],
                  mask: i64, att_ids: &[String], att_reply: &[String], att_partial: &[String]) -> Vec<i64> {
    let mut last = HashMap::new();
    let mut i = 0;
    while i < att_ids.len() {
        if movable_mask(&att_reply[i], &att_partial[i]) != 0 {
            last.insert(att_ids[i].as_str(), i as i64);
        }
        i += 1;
    }
    let mut out = Vec::new();
    let result_source = source(before_fields, mask, 1);
    out.push(result_source);
    let partial_source = source(before_fields, mask, 2);
    out.push(partial_source);
    let activity_source = source(before_fields, mask, 4);
    out.push(activity_source);
    let mut attempts_source = source(before_fields, 0, 8);
    if !before_att_ids.is_empty() || !last.is_empty() { attempts_source = 2; }
    out.push(attempts_source);
    let mut seen = HashSet::new();
    i = 0;
    while i < before_att_ids.len() {
        let id = before_att_ids[i].as_str();
        seen.insert(id);
        let j = row_of(&last, id, att_ids.len() as i64);
        let mut texts = 0;
        if j >= 0 { texts = movable_mask(&att_reply[j as usize], &att_partial[j as usize]); }
        out.push(i as i64);
        out.push(j);
        out.push(source(before_att_mask[i], texts, 1));
        out.push(source(before_att_mask[i], texts, 2));
        i += 1;
    }
    i = 0;
    while i < att_ids.len() {
        let id = att_ids[i].as_str();
        if movable_mask(&att_reply[i], &att_partial[i]) != 0 {
            let fresh = seen.insert(id);
            if fresh {
                let j = row_of(&last, id, att_ids.len() as i64);
                if j >= 0 {
                    let texts = movable_mask(&att_reply[j as usize], &att_partial[j as usize]);
                    out.push(-1);
                    out.push(j);
                    out.push(source(0, texts, 1));
                    out.push(source(0, texts, 2));
                }
            }
        }
        i += 1;
    }
    out
}

pub fn archived_flags(mask: i64, prior: i64) -> i64 {
    let mut out = (mask | prior) & 7;
    if mask & 16 != 0 || prior & 8 != 0 { out += 8; }
    out
}
