// LMAP-DQ hand Rust (written first): Lair 74dc1179 src/backend/session-record-view.ts, `timeOf`, `pickDelegations`,
// `pickCompactions`, the anchor check of `readRecordScope` and the range lookup of `pickRecords`, with
// `RECORD_VIEW_RECENT_RESULTS` and `RESULT_AREA_MODES` of src/shared/turn-diff.ts as fns. Records are per-field slices
// (README.md "Entries"); the picks return indices into them in the original order. `iso_parse` / `digits` /
// `days_from_civil` are copied unchanged from bench/l3/isotime/hand/isotime.rs (the hand side of `ms_from_iso`).
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

const DAY_MS: i64 = 86_400_000;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn digits(b: &[u8], at: usize, n: usize) -> Option<i64> {
    let mut v = 0;
    for &c in &b[at..at + n] {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i64;
    }
    Some(v)
}

fn iso_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let n = b.len();
    if ![10, 20, 24, 25, 29].contains(&n) || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (digits(b, 0, 4)?, digits(b, 5, 2)?, digits(b, 8, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d) * DAY_MS;
    if n == 10 {
        return Some(day);
    }
    if b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (h, mi, s) = (digits(b, 11, 2)?, digits(b, 14, 2)?, digits(b, 17, 2)?);
    if h > 24 || mi > 59 || s > 59 {
        return None;
    }
    let mut zone = 19;
    let mut f = 0;
    if n == 24 || n == 29 {
        if b[19] != b'.' {
            return None;
        }
        f = digits(b, 20, 3)?;
        zone = 23;
    }
    if h == 24 && (mi | s | f) != 0 {
        return None;
    }
    let off = if n == 20 || n == 24 {
        if b[zone] != b'Z' {
            return None;
        }
        0
    } else {
        let sign = match b[zone] { b'+' => 1, b'-' => -1, _ => return None };
        if b[zone + 3] != b':' {
            return None;
        }
        let (oh, om) = (digits(b, zone + 1, 2)?, digits(b, zone + 4, 2)?);
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3_600_000 + om * 60_000)
    };
    Some(day + h * 3_600_000 + mi * 60_000 + s * 1000 + f - off)
}

// RECORD_VIEW_RECENT_RESULTS (turn-diff.ts:31)
pub fn recent_results() -> i64 {
    3
}

// RESULT_AREA_MODES (turn-diff.ts:33) as mode codes: research 1, generate 2, check 3
pub fn result_area_mode(k: i64) -> i64 {
    if k == 0 {
        return 1;
    }
    if k == 1 {
        return 2;
    }
    if k == 2 {
        return 3;
    }
    0
}

// status codes: running 1, completed 2 (every other status is another code); kind code: summary 1
pub fn status_running() -> i64 {
    1
}

pub fn status_completed() -> i64 {
    2
}

pub fn kind_summary() -> i64 {
    1
}

// timeOf: `at ? Date.parse(at) : NaN`, NaN -> -Infinity (i64::MIN)
pub fn time_of(present: i64, at: &str) -> i64 {
    if present == 0 || at.is_empty() {
        return i64::MIN;
    }
    match iso_parse(at) {
        Some(v) => v,
        None => i64::MIN,
    }
}

// the UTF-16 length of a UTF-8 text: one unit per non-continuation byte, two for a 4-byte lead
fn utf16_len(s: &str) -> usize {
    let b = s.as_bytes();
    let mut n = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] & 0xC0 != 0x80 {
            n += 1;
        }
        if b[i] >= 0xF0 {
            n += 1;
        }
        i += 1;
    }
    n
}

// readRecordScope's `ok`: a non-empty string of at most 200 UTF-16 units
fn anchor_item_ok(s: &str) -> bool {
    !s.is_empty() && utf16_len(s) <= 200
}

// readRecordScope: both anchor ids pass `ok` (the host checks the `unknown` shape)
pub fn anchor_ok(a: &str, b: &str) -> i64 {
    (anchor_item_ok(a) && anchor_item_ok(b)) as i64
}

// the first index of `id` in `ids`, or -1 (findIndex)
fn find_index(ids: &[String], id: &str) -> i64 {
    let mut k = 0;
    while k < ids.len() {
        if ids[k] == id {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// pickRecords' anchor lookup: `from * 2^32 + to`, or -1 when either id is missing or from > to
pub fn anchor_range(all_turn_ids: &[String], a: &str, b: &str) -> i64 {
    let from = find_index(all_turn_ids, a);
    let to = find_index(all_turn_ids, b);
    if from >= 0 && to >= 0 && from <= to {
        return from * 4_294_967_296 + to;
    }
    -1
}

// pickDelegations over the visible turns (shown + the anchor range of all_turn_ids)
pub fn pick_delegations(shown_turn_ids: &[String], all_turn_ids: &[String], range: i64, item_turn_id: &[String],
                        item_id: &[String], origin_direct: &[i64], status: &[i64], mode: &[i64], completed_ms: &[i64],
                        has_result: &[i64], undelivered: &[i64], correction_pending: &[i64], apply_scheduled: &[i64],
                        pending_approval: &[i64], pointed_ids: &[String]) -> Vec<i64> {
    let mut visible: HashSet<String> = HashSet::new();
    let mut k = 0;
    while k < shown_turn_ids.len() {
        visible.insert(shown_turn_ids[k].to_owned());
        k += 1;
    }
    if range >= 0 {
        let mut k = (range / 4_294_967_296) as usize;
        let to = (range % 4_294_967_296) as usize;
        while k <= to {
            visible.insert(all_turn_ids[k].to_owned());
            k += 1;
        }
    }
    let mut pointed: HashSet<String> = HashSet::new();
    let mut k = 0;
    while k < pointed_ids.len() {
        pointed.insert(pointed_ids[k].to_owned());
        k += 1;
    }
    // the recent_results() latest completed result delegations, ties keep the earlier one (stable sort)
    let n = item_id.len();
    let (mut r0, mut r1, mut r2): (i64, i64, i64) = (-1, -1, -1);
    let mut i = 0;
    while i < n {
        let m = mode[i];
        if status[i] == status_completed() && (m == result_area_mode(0) || m == result_area_mode(1) || m == result_area_mode(2))
            && completed_ms[i] != i64::MIN && has_result[i] == 1 {
            let t = completed_ms[i];
            if r0 < 0 || t > completed_ms[r0 as usize] {
                r2 = r1;
                r1 = r0;
                r0 = i as i64;
            } else if r1 < 0 || t > completed_ms[r1 as usize] {
                r2 = r1;
                r1 = i as i64;
            } else if r2 < 0 || t > completed_ms[r2 as usize] {
                r2 = i as i64;
            }
        }
        i += 1;
    }
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < n {
        let ii = i as i64;
        if origin_direct[i] == 1 || status[i] == status_running() || undelivered[i] == 1
            || (r0 >= 0 && item_id[i] == item_id[r0 as usize]) || (r1 >= 0 && item_id[i] == item_id[r1 as usize])
            || (r2 >= 0 && item_id[i] == item_id[r2 as usize])
            || correction_pending[i] == 1 || apply_scheduled[i] == 1 || pending_approval[i] == 1
            || visible.contains(item_turn_id[i].as_str()) || pointed.contains(item_id[i].as_str()) {
            out.push(ii);
        }
        i += 1;
    }
    out
}

// pickCompactions over the visible turns (shown + the anchor range of all_turn_ids)
pub fn pick_compactions(shown_turn_ids: &[String], all_turn_ids: &[String], range: i64, after_turn_id: &[String],
                        has_after: &[i64], status: &[i64], kind: &[i64], restart: &[i64], completed_ms: &[i64],
                        covers_turn_id: &[String], has_covers: &[i64]) -> Vec<i64> {
    let mut visible: HashSet<String> = HashSet::new();
    let mut k = 0;
    while k < shown_turn_ids.len() {
        visible.insert(shown_turn_ids[k].to_owned());
        k += 1;
    }
    if range >= 0 {
        let mut k = (range / 4_294_967_296) as usize;
        let to = (range % 4_294_967_296) as usize;
        while k <= to {
            visible.insert(all_turn_ids[k].to_owned());
            k += 1;
        }
    }
    let mut position: HashMap<String, i64> = HashMap::new();
    let mut k = 0;
    while k < all_turn_ids.len() {
        position.insert(all_turn_ids[k].to_owned(), k as i64);
        k += 1;
    }
    let n = after_turn_id.len();
    // the furthest position of a completed restart record
    let mut restart_at: i64 = -1;
    let mut i = 0;
    while i < n {
        if restart[i] == 1 && status[i] == status_completed() && has_after[i] == 1 && !after_turn_id[i].is_empty() {
            if let Some(&p) = position.get(after_turn_id[i].as_str()) {
                if p > restart_at {
                    restart_at = p;
                }
            }
        }
        i += 1;
    }
    // the first record with the latest completion time
    let mut latest: i64 = -1;
    let mut i = 0;
    while i < n {
        if completed_ms[i] != i64::MIN && (latest < 0 || completed_ms[i] > completed_ms[latest as usize]) {
            latest = i as i64;
        }
        i += 1;
    }
    let last = n as i64 - 1;
    let nt = all_turn_ids.len();
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < n {
        let ii = i as i64;
        if ii == last || ii == latest || status[i] == status_running() || has_after[i] != 1 || after_turn_id[i].is_empty() {
            out.push(ii);
        } else {
            match position.get(after_turn_id[i].as_str()) {
                None => out.push(ii),
                Some(&p) => {
                    let done = status[i] == status_completed();
                    if visible.contains(after_turn_id[i].as_str())
                        || (restart_at >= 0 && restart[i] == 1 && done && p == restart_at)
                        || (kind[i] == kind_summary() && done && nt > 0
                            && ((has_covers[i] == 1 && covers_turn_id[i] == all_turn_ids[nt - 1])
                                || after_turn_id[i] == all_turn_ids[nt - 1])) {
                        out.push(ii);
                    }
                }
            }
        }
        i += 1;
    }
    out
}
