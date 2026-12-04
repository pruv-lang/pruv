// LMAP-DW hand Rust (written first): Lair b64726c5 src/backend/delegation-activity.ts, `record` / `take` / `progress` /
// `markDropped` of `createDelegationActivity` as one fold over a delegation's event list, `attachActivity` as a verdict
// code, and the UTF-16 unit cuts of `slice(0, n)` / `slice(-n)` as byte ends. Constants of delegation-activity.ts:8 and
// src/shared/delegation-types.ts:65-67, the kind / state lists of src/shared/schedule-lists.ts:19-20 as codes
// (README.md "Entries").
#![allow(dead_code)]
use std::collections::HashMap;

// SEEN_MAX (delegation-activity.ts:8)
pub fn seen_max() -> i64 { 10_000 }
// DELEGATION_ACTIVITY_MAX / _TARGET_MAX / _OUTPUT_MAX (delegation-types.ts:65-67)
pub fn activity_max() -> i64 { 300 }
pub fn target_max() -> i64 { 500 }
pub fn output_max() -> i64 { 600 }
// `run.last = item.title.slice(0, 200)` and the default tool `item.title.slice(0, 100)`
pub fn last_max() -> i64 { 200 }
pub fn tool_max() -> i64 { 100 }

// kinds: read 0, search 1, list 2, command 3, web 4, edit 5, other 6; states: started 0, ok 1, error 2, unknown 3
pub fn kind_count() -> i64 { 7 }
pub fn kind_other() -> i64 { 6 }
pub fn state_count() -> i64 { 4 }
pub fn state_started() -> i64 { 0 }
pub fn state_error() -> i64 { 2 }
pub fn state_unknown() -> i64 { 3 }

// the UTF-16 width of the char a byte starts: 0 for a continuation byte, 2 for a 4-byte lead, else 1
fn width(c: u8) -> i64 {
    let mut w: i64 = 0;
    if c < 128 || c >= 192 {
        w = 1;
    }
    if c >= 240 {
        w = 2;
    }
    w
}

// `t.slice(0, units)`: the byte end of the longest char prefix of at most `units` UTF-16 units
pub fn cut_head(t: &str, units: i64) -> i64 {
    let b = t.as_bytes();
    let mut u: i64 = 0;
    let mut i: usize = 0;
    while i < b.len() {
        let w = width(b[i]);
        if w > 0 {
            if u + w > units {
                return i as i64;
            }
            u += w;
        }
        i += 1;
    }
    b.len() as i64
}

// `t.slice(-units)`: the byte start of the longest char suffix of at most `units` UTF-16 units
pub fn cut_tail(t: &str, units: i64) -> i64 {
    let b = t.as_bytes();
    let mut u: i64 = 0;
    let mut i: usize = b.len();
    let mut start: usize = b.len();
    while i > 0 {
        i -= 1;
        let w = width(b[i]);
        if w > 0 {
            if u + w > units {
                return start as i64;
            }
            u += w;
            start = i;
        }
    }
    0
}

// attachActivity: 0 nothing (total <= 0), 1 the summary only, 2 the summary and the details
pub fn attach_verdict(total: i64, kept: i64) -> i64 {
    if total <= 0 {
        return 0;
    }
    if kept > 0 {
        return 2;
    }
    1
}

// `record` over the events in order (+ `markDropped` when `dropped != 0`), then `take` / `progress`. Packed result:
// per event its slot (>= 0, a kept detail), -1 (no kept detail), -2 (a new id over SEEN_MAX, ignored); per kept detail
// its final kind, state; then total, the 7 kind counts, failed, unconfirmed, capped, tools, the event that set `last`.
pub fn fold_activity(ids: &[String], has_kind: &[i64], kind: &[i64], has_state: &[i64], state: &[i64], dropped: i64)
    -> Vec<i64> {
    let n = ids.len() as i64;
    let mut cap = n;
    if cap > seen_max() {
        cap = seen_max();
    }
    let mut slot_of: HashMap<String, i64> = HashMap::new();
    let mut slot_kind: Vec<i64> = vec![0; cap as usize];
    let mut slot_state: Vec<i64> = vec![0; cap as usize];
    let mut kinds: Vec<i64> = vec![0; kind_count() as usize];
    let mut states: Vec<i64> = vec![0; state_count() as usize];
    let mut used: i64 = 0;
    let mut tools: i64 = 0;
    let mut capped: i64 = 0;
    if dropped != 0 {
        capped = 1;
    }
    let mut last: i64 = -1;
    let mut out: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < n {
        let iu = i as usize;
        match slot_of.get(ids[iu].as_str()) {
            None => {
                if used >= cap {
                    capped = 1;
                    out.push(-2);
                } else {
                    let mut k = kind_other();
                    if has_kind[iu] == 1 {
                        k = kind[iu];
                    }
                    let mut s = state_unknown();
                    if has_state[iu] == 1 {
                        s = state[iu];
                    }
                    slot_of.insert(ids[iu].to_owned(), used);
                    slot_kind[used as usize] = k;
                    slot_state[used as usize] = s;
                    kinds[k as usize] += 1;
                    states[s as usize] += 1;
                    tools += 1;
                    last = i;
                    if used < activity_max() {
                        out.push(used);
                    } else {
                        capped = 1;
                        out.push(-1);
                    }
                    used += 1;
                }
            }
            Some(&slot) => {
                // a stored slot is below `used` (map_get carries no fact about values in Pruv, LMAPDO-V1: same guard)
                if slot < 0 || slot >= used {
                    out.push(-1);
                } else {
                    let ks = slot_state[slot as usize];
                    let kk = slot_kind[slot as usize];
                    let mut s = ks;
                    if has_state[iu] == 1 && (state[iu] != state_started() || ks == state_started()) {
                        s = state[iu];
                    }
                    let mut k = kk;
                    if has_kind[iu] == 1 {
                        k = kind[iu];
                    }
                    if s != ks {
                        states[ks as usize] -= 1;
                        states[s as usize] += 1;
                        slot_state[slot as usize] = s;
                    }
                    if k != kk {
                        kinds[kk as usize] -= 1;
                        kinds[k as usize] += 1;
                        slot_kind[slot as usize] = k;
                    }
                    if slot < activity_max() {
                        out.push(slot);
                    } else {
                        out.push(-1);
                    }
                }
            }
        }
        i += 1;
    }
    let mut kept = used;
    if kept > activity_max() {
        kept = activity_max();
    }
    let mut q: i64 = 0;
    while q < kept {
        out.push(slot_kind[q as usize]);
        out.push(slot_state[q as usize]);
        q += 1;
    }
    out.push(used);
    let mut c: i64 = 0;
    while c < kind_count() {
        out.push(kinds[c as usize]);
        c += 1;
    }
    out.push(states[state_error() as usize]);
    out.push(states[state_started() as usize] + states[state_unknown() as usize]);
    out.push(capped);
    out.push(tools);
    out.push(last);
    out
}
