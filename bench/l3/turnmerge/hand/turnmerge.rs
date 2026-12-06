// LMAP-LN hand Rust: the renderer half of the turn / record diff protocol, Lair src/renderer/state.ts (8bd72631)
// lines 1176-1265. The host keeps the objects, the signature WeakMaps (here a has_sig column) and the result arrays.
// A merge plan is [status, code..]: status 0 leave unchanged, 1 merged, 2 mismatch (null); a code >= 0 is a received
// index, a code < 0 is the kept index -1 - code. Same fns in the same order as root.pruv.
use std::collections::HashMap;

// TURN_DIFF_KNOWN_MAX (shared/turn-diff.ts:7)
pub fn turn_diff_known_max() -> i64 { 1000 }

// RECORD_DIFF_KNOWN_MAX (shared/turn-diff.ts:17)
pub fn record_diff_known_max() -> i64 { 5000 }

// knownTurnsOf (state.ts:1180): positions of the known entries, newest first
pub fn known_turns(has_sig: &[bool]) -> Vec<i64> {
    let n = has_sig.len();
    let max = turn_diff_known_max() as usize;
    let mut out: Vec<i64> = Vec::with_capacity(if n < max { n } else { max });
    let mut i = n;
    while i > 0 {
        i -= 1;
        if has_sig[i] && out.len() < max {
            out.push(i as i64);
        }
    }
    out
}

// one column of knownRecordsOf (state.ts:1197): positions of the known entries, oldest first
pub fn known_records(has_sig: &[bool]) -> Vec<i64> {
    let n = has_sig.len();
    let max = record_diff_known_max() as usize;
    let mut out: Vec<i64> = Vec::with_capacity(if n < max { n } else { max });
    let mut i = 0;
    while i < n {
        if has_sig[i] && out.len() < max {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

// id -> index, the last index wins (the `fresh` maps, byDel, byComp)
fn index_last<'a>(ids: &'a Vec<String>) -> HashMap<&'a str, i64> {
    let mut map: HashMap<&str, i64> = HashMap::new();
    let mut i = 0;
    while i < ids.len() {
        map.insert(&ids[i], i as i64);
        i += 1;
    }
    map
}

// id -> index, the earliest index wins (byId, filled newest to oldest)
fn index_first<'a>(ids: &'a Vec<String>) -> HashMap<&'a str, i64> {
    let mut map: HashMap<&str, i64> = HashMap::new();
    let mut i = ids.len();
    while i > 0 {
        i -= 1;
        map.insert(&ids[i], i as i64);
    }
    map
}

// the `for (const id of order)` loop of mergeRecordArray / mergeTurnDiff
fn merge_walk(order: &Vec<String>, fresh: &HashMap<&str, i64>, kept: &HashMap<&str, i64>) -> Vec<i64> {
    let n = order.len();
    let mut out: Vec<i64> = Vec::with_capacity(n + 1);
    out.push(1);
    let mut i = 0;
    while i < n {
        match fresh.get(order[i].as_str()) {
            Some(&at) => out.push(at),
            None => match kept.get(order[i].as_str()) {
                Some(&old) => out.push(-1 - old),
                None => {
                    out[0] = 2;
                    return out;
                }
            },
        }
        i += 1;
    }
    out
}

// mergeRecordArray (state.ts:1218)
pub fn merge_array(order_given: bool, received_ids: &Vec<String>, order: &Vec<String>, kept_ids: &Vec<String>) -> Vec<i64> {
    if !order_given {
        return vec![0];
    }
    let fresh = index_last(received_ids);
    let kept = index_last(kept_ids);
    merge_walk(order, &fresh, &kept)
}

// mergeRecordDiff (state.ts:1239) over the two plan statuses
pub fn record_diff_result(delegations: i64, compactions: i64) -> i64 {
    if delegations == 2 || compactions == 2 {
        return -1;
    }
    let mut present = 0;
    if delegations == 1 {
        present = 1;
    }
    if compactions == 1 {
        present += 2;
    }
    present
}

// mergeTurnDiff (state.ts:1247)
pub fn merge_turns(has_session: bool, order_given: bool, received_ids: &Vec<String>, order: &Vec<String>,
                   kept_ids: &Vec<String>) -> Vec<i64> {
    if !has_session || !order_given {
        return vec![2];
    }
    let fresh = index_last(received_ids);
    let kept = index_first(kept_ids);
    merge_walk(order, &fresh, &kept)
}
