// LMAP-FK hand Rust: the decision half of Lair src/backend/turn-diff.ts (d4ba65e3) with the constants of
// src/shared/turn-diff.ts. The host keeps turnSignature (one sig per item and the order sig), the SigFn cache, the
// prototype / typeof checks (type codes per entry) and the result assembly. Same fns in the same order as root.pruv.
use std::collections::{HashMap, HashSet};

// TURN_DIFF_KNOWN_MAX (shared/turn-diff.ts:7)
pub fn turn_diff_known_max() -> i64 { 1000 }

// TURN_DIFF_TEXT_MAX (shared/turn-diff.ts:9)
pub fn turn_diff_text_max() -> i64 { 128 }

// TURN_DIFF_SIG_LENGTH (shared/turn-diff.ts:11), used by the host's turnSignature
pub fn turn_diff_sig_length() -> i64 { 22 }

// RECORD_DIFF_KNOWN_MAX (shared/turn-diff.ts:17)
pub fn record_diff_known_max() -> i64 { 5000 }

// SNAPSHOT_DIFF_FIELDS (shared/turn-diff.ts:36): 0 engines, 1 engine, 2 worktrees
pub fn snapshot_diff_field_count() -> i64 { 3 }

// SNAPSHOT_KNOWN_SESSIONS_MAX (shared/turn-diff.ts:39)
pub fn snapshot_known_sessions_max() -> i64 { 5000 }

// SNAPSHOT_KNOWN_TEXT_MAX (shared/turn-diff.ts:41)
pub fn snapshot_known_text_max() -> i64 { 64 }

// whether `s` is longer than `max` UTF-16 units: counted from the UTF-8 bytes (every non-continuation byte is one
// unit, a 4-byte lead one more); a text of at most `max` bytes has at most `max` units
fn units_over(s: &str, max: i64) -> bool {
    let b = s.as_bytes();
    if b.len() as i64 <= max {
        return false;
    }
    let mut n: i64 = 0;
    let mut i = 0;
    while i < b.len() {
        let x = b[i];
        if x < 0x80 || x >= 0xC0 {
            n += 1;
        }
        if x >= 0xF0 {
            n += 1;
        }
        i += 1;
    }
    n > max
}

// checkedKnown (turn-diff.ts:15) and one checkedRecords column (52): at most `max_count` entries, every value a text
// (kind 0) and every key and value at most `max_text` units; false -> the host uses the empty table
pub fn known_ok(kinds: &Vec<i64>, keys: &Vec<String>, values: &Vec<String>, max_count: i64, max_text: i64) -> bool {
    if kinds.len() as i64 > max_count {
        return false;
    }
    let mut i = 0;
    while i < kinds.len() {
        if kinds[i] != 0 || units_over(&keys[i], max_text) || units_over(&values[i], max_text) {
            return false;
        }
        i += 1;
    }
    true
}

// an owned copy of a borrowed text (only the Pruv tables need it: the hand ones borrow)
fn own(w: &str) -> String {
    w.to_string()
}

// diffSessionState (turn-diff.ts:33): the indexes of the turns to send (not in the known table with the same sig)
pub fn diff_sent(ids: &Vec<String>, sigs: &Vec<String>, known_keys: &Vec<String>, known_values: &Vec<String>) -> Vec<i64> {
    let mut table: HashMap<&str, &str> = HashMap::new();
    let mut k = 0;
    while k < known_keys.len() {
        table.insert(&known_keys[k], &known_values[k]);
        k += 1;
    }
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < ids.len() {
        match table.get(ids[i].as_str()) {
            Some(v) => {
                if *v != sigs[i] {
                    out.push(i as i64);
                }
            }
            None => out.push(i as i64),
        }
        i += 1;
    }
    out
}

// diffRecordArray (turn-diff.ts:67): `[0]` when an element id is not a text (null: the whole array), else `[1]` and
// the indexes of the elements to send
pub fn record_diff(id_is_text: &Vec<bool>, ids: &Vec<String>, sigs: &Vec<String>, known_keys: &Vec<String>,
                   known_values: &Vec<String>) -> Vec<i64> {
    let mut table: HashMap<&str, &str> = HashMap::new();
    let mut k = 0;
    while k < known_keys.len() {
        table.insert(&known_keys[k], &known_values[k]);
        k += 1;
    }
    let mut out: Vec<i64> = vec![1];
    let mut i = 0;
    while i < ids.len() {
        if !id_is_text[i] {
            return vec![0];
        }
        match table.get(ids[i].as_str()) {
            Some(v) => {
                if *v != sigs[i] {
                    out.push(i as i64);
                }
            }
            None => out.push(i as i64),
        }
        i += 1;
    }
    out
}

// applyKnownDiff (turn-diff.ts:103) and the turns / records part of diffSnapshot (189): 0 unchanged, 1 the turn diff
// only, 2 the turn diff then the record diff
pub fn apply_plan(known_given: bool, has_session: bool, records_given: bool) -> i64 {
    if !known_given || !has_session {
        return 0;
    }
    if !records_given {
        return 1;
    }
    2
}

// isSignatureText (turn-diff.ts:122)
pub fn sig_text_ok(is_text: bool, s: &str) -> bool {
    is_text && !units_over(s, snapshot_known_text_max())
}

// checkedSnapshotKnown (turn-diff.ts:127): false when the whole known is the empty one. Kinds: 0 absent, 1 an array /
// text / plain object, 2 any other value; field kinds 0 absent, 1 text, 2 any other value; session kinds 0 text.
pub fn snapshot_known_ok(sessions_kind: i64, session_kinds: &Vec<i64>, sessions: &Vec<String>, order_kind: i64,
                         order: &str, fields_kind: i64, field_kinds: &Vec<i64>, fields: &Vec<String>) -> bool {
    if sessions_kind == 2 {
        return false;
    }
    if sessions_kind == 1 {
        if session_kinds.len() as i64 > snapshot_known_sessions_max() {
            return false;
        }
        let mut i = 0;
        while i < session_kinds.len() {
            if !sig_text_ok(session_kinds[i] == 0, &sessions[i]) {
                return false;
            }
            i += 1;
        }
    }
    if order_kind == 2 {
        return false;
    }
    if order_kind == 1 && !sig_text_ok(true, order) {
        return false;
    }
    if fields_kind == 2 {
        return false;
    }
    if fields_kind == 1 {
        let mut j = 0;
        while j < field_kinds.len() {
            if field_kinds[j] != 0 && !sig_text_ok(field_kinds[j] == 1, &fields[j]) {
                return false;
            }
            j += 1;
        }
    }
    true
}

// diffSnapshot (turn-diff.ts:170): the indexes of the session items to send (sig not in the known list)
pub fn snapshot_sent(sigs: &Vec<String>, have: &Vec<String>) -> Vec<i64> {
    let mut set: HashSet<&str> = HashSet::new();
    let mut k = 0;
    while k < have.len() {
        set.insert(&have[k]);
        k += 1;
    }
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < sigs.len() {
        if !set.contains(sigs[i].as_str()) {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

// diffSnapshot (turn-diff.ts:181): the field numbers to omit (present, and the known sig equals its sig)
pub fn fields_omitted(present: &Vec<bool>, sigs: &Vec<String>, known_present: &Vec<bool>, known: &Vec<String>) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < present.len() {
        if present[i] && known_present[i] && known[i] == sigs[i] {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

// diffSnapshot (turn-diff.ts:200): whether `sessionOrder` is sent (the known order sig is absent or differs)
pub fn order_sent(known_given: bool, known: &str, sig: &str) -> bool {
    !known_given || known != sig
}
