// LMAP-DI hand Rust: Lair 125f84be src/logic/write-undo.ts (`CHECKPOINT_KEEP_REQUESTS`, `undoSources`) and
// src/backend/delegation-retention.ts (`RELEASED_HOLD_MS`, `releasedCheckpointAttempt`, `referencedCheckpoints`),
// written as a Rust programmer would: per-field params with i64 codes (README "Entries"), flat file lists cut by
// cumulative ends, `Date.parse` as the ISO parse of the isotime lib (copied below from bench/l3/isotime/hand).
// Same pub fns in the same order as root.pruv.

// attempt / item status codes
const COMPLETED: i64 = 1;
const STOPPED: i64 = 4;
// op kind and stage codes
const APPLY: i64 = 0;
const UNDO: i64 = 1;
const PREPARING: i64 = 0;
const WRITING: i64 = 1;
const DONE: i64 = 2;
const INTERRUPTED: i64 = 5;
// file result codes
const WRITTEN: i64 = 1;
const DELETED: i64 = 2;
// outcome kind codes
const APPLIED: i64 = 0;
const DISCARDED: i64 = 1;
// placeRemoved.reason code
const NO_CHANGES: i64 = 1;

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

// isotime ms_from_iso (R-6k-1): the two ISO forms Lair writes, None for any other text
fn ms_from_iso(text: &str) -> Option<i64> {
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

// ---------------------------------------------------------------- write-undo.ts

pub fn checkpoint_keep_requests() -> i64 {
    100
}

// `ops.map(op => op.kind === 'undo' && op.stage === 'done').lastIndexOf(true) + 1`; the op count when undo expired
fn undo_start(undo_expired: bool, op_kind: &[i64], op_stage: &[i64]) -> usize {
    if undo_expired {
        return op_kind.len();
    }
    let mut i = op_kind.len();
    while i > 0 {
        if op_kind[i - 1] == UNDO && op_stage[i - 1] == DONE {
            return i;
        }
        i -= 1;
    }
    0
}

// the file cut of op `j`: `file_end[j - 1]..file_end[j]`
fn files_from(file_end: &[i64], j: usize) -> usize {
    if j == 0 { 0 } else { file_end[j - 1] as usize }
}

// `op.files.some(file => file.result === 'written' || file.result === 'deleted')`
fn touched(file_result: &[i64], lo: usize, hi: usize) -> bool {
    file_result[lo..hi].iter().any(|&r| r == WRITTEN || r == DELETED)
}

pub fn undo_sources(undo_expired: bool, op_kind: &[i64], op_stage: &[i64], file_end: &[i64], file_result: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let start = undo_start(undo_expired, op_kind, op_stage);
    for j in start..op_kind.len() {
        if op_kind[j] == APPLY && touched(file_result, files_from(file_end, j), file_end[j] as usize) {
            out.push(j as i64);
        }
    }
    out
}

// ---------------------------------------------------------------- delegation-retention.ts

pub fn released_hold_ms() -> i64 {
    6 * 60 * 60 * 1000
}

// `['completed', 'failed', 'timeout', 'stopped'].includes(status)`
fn ended(status: i64) -> bool {
    COMPLETED <= status && status <= STOPPED
}

// `at !== undefined && Number.isFinite(Date.parse(at)) && Date.parse(at) <= now - hold` ("" is absent)
fn past(at: &str, now: i64, hold: i64) -> bool {
    match ms_from_iso(at) {
        Some(t) => t <= now - hold,
        None => false,
    }
}

// no attempt still busy (`!ended || pid || resultUnknown`) and no op mid-way (`preparing | writing | interrupted`)
fn write_settled(att_status: &[i64], att_pid: &[i64], att_unknown: &[i64], op_stage: &[i64]) -> bool {
    for k in 0..att_status.len() {
        if !ended(att_status[k]) || att_pid[k] != 0 || att_unknown[k] != 0 {
            return false;
        }
    }
    !op_stage.iter().any(|&s| s == PREPARING || s == WRITING || s == INTERRUPTED)
}

// releasedCheckpointAttempt past `!write`, with the stamps already judged by `past`
#[allow(clippy::too_many_arguments)]
fn released(item_status: i64, attempt_status: i64, has_place: bool, has_pid: bool, unknown: bool, settled: bool,
            completed_past: bool, removed_past: bool, removed_reason: i64, files_len: i64, files_error: bool,
            blocked: bool, outcome_kind: i64, outcome_past: bool, hold: i64) -> bool {
    if !ended(item_status) || !ended(attempt_status) || has_place || has_pid || unknown || !completed_past
        || !removed_past || (hold > 0 && outcome_kind >= 0 && !outcome_past) || !settled {
        return false;
    }
    ((outcome_kind == APPLIED || outcome_kind == DISCARDED) && outcome_past)
        || (removed_reason == NO_CHANGES && files_len == 0 && !files_error && !blocked)
}

#[allow(clippy::too_many_arguments)]
pub fn released_checkpoint_attempt(item_status: i64, has_write: bool, attempt_status: i64, attempt_has_place: bool,
                                   attempt_has_pid: bool, attempt_result_unknown: bool, completed_at: &Option<String>,
                                   place_removed_at: &Option<String>, place_removed_reason: i64, files_len: i64,
                                   files_error: bool, blocked: bool, outcome_kind: i64, outcome_at: &Option<String>,
                                   other_status: &[i64], other_pid: &[i64], other_unknown: &[i64], op_stage: &[i64],
                                   now: i64, hold: i64) -> bool {
    if !has_write {
        return false;
    }
    let completed_past = completed_at.as_deref().is_some_and(|t| past(t, now, hold));
    let removed_past = place_removed_at.as_deref().is_some_and(|t| past(t, now, hold));
    let outcome_past = outcome_at.as_deref().is_some_and(|t| past(t, now, hold));
    let settled = write_settled(other_status, other_pid, other_unknown, op_stage);
    released(item_status, attempt_status, attempt_has_place, attempt_has_pid, attempt_result_unknown, settled,
             completed_past, removed_past, place_removed_reason, files_len, files_error, blocked, outcome_kind,
             outcome_past, hold)
}

// `undoAttempts.has(id)`: an op of undoSources made by attempt `id` that wrote a file not merged
fn undo_keeps(start: usize, op_kind: &[i64], op_attempt: &[String], file_end: &[i64], file_result: &[i64],
              file_merged: &[i64], id: &str) -> bool {
    for j in start..op_kind.len() {
        if op_kind[j] == APPLY && op_attempt[j] == id {
            for f in files_from(file_end, j)..file_end[j] as usize {
                if file_result[f] == WRITTEN && file_merged[f] == 0 {
                    return true;
                }
            }
        }
    }
    false
}

// `ids.push(id)` then `ids.filter(Boolean)`
fn push_id(ids: &mut Vec<String>, id: &str) {
    if !id.is_empty() {
        ids.push(id.to_string());
    }
}

#[allow(clippy::too_many_arguments)]
pub fn referenced_checkpoints(item_status: i64, has_write: bool, base: &str, outcome_kind: i64, outcome_at: &str,
                              undo_expired: bool, att_status: &[i64], att_place: &[i64], att_pid: &[i64],
                              att_unknown: &[i64], att_completed: &[String], att_removed_at: &[String],
                              att_removed_reason: &[i64], att_files_len: &[i64], att_files_error: &[i64],
                              att_blocked: &[i64], att_id: &[String], att_start: &[String], att_after: &[String],
                              op_kind: &[i64], op_stage: &[i64], op_attempt: &[String], op_before: &[String],
                              op_after: &[String], file_end: &[i64], file_result: &[i64], file_merged: &[i64],
                              now: i64) -> Vec<String> {
    let mut ids = Vec::new();
    if !has_write {
        return ids;
    }
    push_id(&mut ids, base);
    let start = undo_start(undo_expired, op_kind, op_stage);
    let settled = write_settled(att_status, att_pid, att_unknown, op_stage);
    let outcome_past = past(outcome_at, now, 0);
    for k in 0..att_status.len() {
        let kept = item_status < 0
            || !released(item_status, att_status[k], att_place[k] != 0, att_pid[k] != 0, att_unknown[k] != 0, settled,
                         past(&att_completed[k], now, 0), past(&att_removed_at[k], now, 0), att_removed_reason[k],
                         att_files_len[k], att_files_error[k] != 0, att_blocked[k] != 0, outcome_kind, outcome_past, 0);
        if kept {
            push_id(&mut ids, &att_start[k]);
            push_id(&mut ids, &att_after[k]);
        } else if undo_keeps(start, op_kind, op_attempt, file_end, file_result, file_merged, &att_id[k]) {
            push_id(&mut ids, &att_after[k]);
        }
    }
    for j in 0..op_kind.len() {
        push_id(&mut ids, &op_before[j]);
        push_id(&mut ids, &op_after[j]);
    }
    ids
}
