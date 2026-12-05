fn contains_prefix(ids: &[String], end: i64, id: &str) -> bool {
    let mut j = 0;
    while j < end {
        let candidate: &str = &ids[j as usize];
        if candidate == id { return true; }
        j += 1;
    }
    return false;
}

pub fn merge_holds(known: &[String], incoming: &[String], overflow: bool) -> Vec<i64> {
    let mut out = Vec::new();
    let over = overflow;
    let mut i = 0;
    while i < incoming.len() as i64 {
        let id: &str = &incoming[i as usize];
        if !contains_prefix(known, known.len() as i64, id) && !contains_prefix(incoming, i, id) {
            if known.len() as i64 >= 50 - out.len() as i64 {
                out.push(1);
                return out;
            }
            out.push(i);
        }
        i += 1;
    }
    if over {
        out.push(1);
    } else {
        out.push(0);
    }
    return out;
}

pub fn merged_peers(record_peers: &[String], slot_sessions: &[String], slot_overflow: bool, record_overflow: bool) -> Vec<i64> {
    let mut out = Vec::new();
    let record_len = record_peers.len() as i64;
    let mut need = slot_overflow && !record_overflow;
    let mut probe = 0;
    while !need && probe < slot_sessions.len() as i64 {
        let id: &str = &slot_sessions[probe as usize];
        need = !contains_prefix(record_peers, record_len, id);
        probe += 1;
    }
    if !need { return out; }

    let over = slot_overflow || record_overflow;
    let mut i = 0;
    while i < record_len {
        let id: &str = &record_peers[i as usize];
        if !contains_prefix(record_peers, i, id) {
            if out.len() == 50 {
                out.push(1);
                return out;
            }
            out.push(i);
        }
        i += 1;
    }
    let mut s = 0;
    while s < slot_sessions.len() as i64 {
        let id: &str = &slot_sessions[s as usize];
        if !contains_prefix(record_peers, record_len, id) && !contains_prefix(slot_sessions, s, id) {
            if out.len() == 50 {
                out.push(1);
                return out;
            }
            out.push(record_len + s);
        }
        s += 1;
    }
    if over {
        out.push(1);
    } else {
        out.push(0);
    }
    return out;
}

pub fn after_gate(has_before: bool, same_session: bool, same_turn: bool, stage_after: bool, owner_request: bool, broken: bool, unconfirmed: bool) -> bool {
    return has_before && same_session && same_turn && stage_after && owner_request && !broken && !unconfirmed;
}

pub fn before_gate(found: bool, same_session: bool, same_turn: bool, stage_before: bool, same_key: bool) -> bool {
    return found && same_session && same_turn && stage_before && same_key;
}

pub fn use_direct(after_interleaved: bool, after_has_peers: bool, after_peers_overflow: bool, slot_has_concurrent: bool, slot_overflow: bool, before_interleaved: bool, before_has_peers: bool, before_peers_overflow: bool) -> bool {
    return after_interleaved || after_has_peers || after_peers_overflow || slot_has_concurrent || slot_overflow || before_interleaved || before_has_peers || before_peers_overflow;
}

pub fn changed_code(has_direct: bool, direct_overflow: bool, direct_any: bool, after_interleaved: bool, after_any_changes: bool, after_changes_overflow: bool, has_prev: bool, prev_is_before: bool, broken: bool, unconfirmed: bool) -> i64 {
    if has_direct {
        if direct_overflow { return -1; }
        if direct_any { return 1; }
        return 0;
    }
    if after_interleaved { return -1; }
    if after_any_changes || after_changes_overflow { return 1; }
    if has_prev && prev_is_before && !broken && !unconfirmed { return 0; }
    return -1;
}

pub fn listing_gate(has_direct: bool, direct_overflow: bool, has_prev: bool, changes_overflow: bool) -> bool {
    return (has_direct && !direct_overflow) || (!has_direct && has_prev && !changes_overflow);
}

pub fn walk_needed(has_direct: bool, prev_is_before: bool) -> bool {
    return !has_direct && !prev_is_before;
}

pub fn walk_step(step: i64, has_record: bool, changes_overflow: bool, owner_is_request: bool, same_session: bool, same_turn: bool, stage_op: bool, broken: bool, unconfirmed: bool, has_op_id: bool) -> i64 {
    if step >= 20 || !has_record || changes_overflow { return 0; }
    if owner_is_request && same_session && same_turn && stage_op && !broken && !unconfirmed { return 1; }
    if stage_op && has_op_id && !owner_is_request { return 2; }
    return 0;
}

pub fn change_kind(status: &str, before_truncated: bool, after_truncated: bool, excluded_before: bool, excluded_after: bool) -> i64 {
    let bytes = status.as_bytes();
    if bytes.is_empty() { return 0; }
    let first = bytes[0];
    if first == 65 && !before_truncated && !excluded_before { return 1; }
    if first == 68 && !after_truncated && !excluded_after { return 2; }
    if first == 77 || first == 84 { return 3; }
    return 0;
}

pub fn engine_merge(found: bool, covered: bool, kind: i64) -> i64 {
    if found { return 0; }
    if covered { return -1; }
    if kind == 4 { return 3; }
    return kind;
}

pub fn unrelated(hold_above_slot: bool, slot_above_hold: bool) -> bool {
    return !hold_above_slot && !slot_above_hold;
}

pub fn beside(any_unrelated: bool, peers: &[String], hold_sessions: &[String]) -> bool {
    if any_unrelated { return true; }
    let mut i = 0;
    while i < peers.len() as i64 {
        let id: &str = &peers[i as usize];
        if !contains_prefix(hold_sessions, hold_sessions.len() as i64, id) { return true; }
        i += 1;
    }
    return false;
}

pub fn file_flags(source: i64, rel_below: bool, in_reported: bool, beside_or_overflow: bool, foreign: bool) -> i64 {
    if source == 1 && rel_below { return 0; }
    let mut uncertain = source == 1 && beside_or_overflow && !in_reported;
    if foreign {
        if source == 1 { return 0; }
        if source == 3 { uncertain = true; }
    }
    if uncertain { return 2; }
    return 1;
}

pub fn listed_counts(total: i64) -> Vec<i64> {
    let mut out = Vec::new();
    if total <= 100 {
        out.push(total);
        out.push(0);
    } else {
        out.push(100);
        out.push(total - 100);
    }
    return out;
}
