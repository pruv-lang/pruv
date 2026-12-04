// LMAP-EE hand Rust: Lair 38275d93 src/backend/delegation-restore.ts (decision half), the `lastAttemptRun` of
// src/backend/delegation/runs.ts and the `attemptLive` of src/backend/delegation-write.ts, written as a Rust programmer
// would: per-field i64 code params (README "Entries"), index / per-item code results, the host writes the records.
// `run_end_of` is LMAP-BJ's (bench/l3/reportframe/hand/reportframe.rs), unchanged. Same pub fns in the same order as root.pruv.

// status codes (reportframe): running 0, completed 1, failed 2, timeout 3, stopped 4, interrupted 5, unknown 6
const RUNNING: i64 = 0;
const COMPLETED: i64 = 1;
const FAILED: i64 = 2;
const TIMEOUT: i64 = 3;
const STOPPED: i64 = 4;
const INTERRUPTED: i64 = 5;
const UNKNOWN: i64 = 6;
// attempt-only status
const PREPARING: i64 = 7;
// mode codes
const WRITE: i64 = 1;
const COMMAND: i64 = 2;
// result-file stopReason codes
const STOP: i64 = 1;
const DISCONNECT: i64 = 2;
// item stopReason codes
const CLOSING: i64 = 1;
const STOP_TIMEOUT: i64 = 2;
// unknown reason codes
const FILE_MISSING_GONE: i64 = 1;
const FILE_MISSING_UNCHECKED: i64 = 2;
const NOT_REAPED: i64 = 3;
const WORKER: i64 = 4;
const WORKER_GONE: i64 = 5;
const WORKER_UNCHECKED: i64 = 6;
// unknown process codes
const GONE: i64 = 1;
const UNCHECKED: i64 = 2;
// group codes (holdDelivery order)
const G_INTERRUPTED: i64 = 0;
const G_RESTORED: i64 = 1;
const G_UNKNOWN: i64 = 2;
// main apply codes
const SCHEDULED: i64 = 0;
const BY_USER: i64 = 0;
const BY_AUTO: i64 = 1;
// op stage codes
const OP_PREPARING: i64 = 0;
const OP_WRITING: i64 = 1;

// status | interruption << 3 | reason << 4 | process << 8
fn pack(status: i64, interruption: i64, reason: i64, process: i64) -> i64 {
    status + interruption * 8 + reason * 16 + process * 256
}

// clearUnconfirmedCorrection over every non-running item (l11, l178): 1 per cleared item, else 0
pub fn clear_corrections(status: &[i64], delivered: &[i64], corrected: &[i64], corr_delivered: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(status.len());
    for i in 0..status.len() {
        out.push((status[i] != RUNNING && delivered[i] == 0 && (corrected[i] != 0 || corr_delivered[i] != 0)) as i64);
    }
    out
}

// the readCommandResult shape check (l88-93): usable or undefined
pub fn result_usable(has_output_file: i64, is_object: i64, id_match: i64, attempt_match: i64, code_ok: i64, reaped_bool: i64) -> bool {
    has_output_file != 0 && is_object != 0 && id_match != 0 && attempt_match != 0 && code_ok != 0 && reaped_bool != 0
}

// restoreCommandEnd (l108) with markUnknown (l26): packed status / interruption / reason / process
pub fn command_end(has_result: i64, pid_present: i64, pid_gone: i64, stop_reason: i64, reaped: i64, item_stop_reason: i64, code: i64) -> i64 {
    if has_result == 0 {
        if pid_present != 0 && pid_gone != 0 {
            return pack(UNKNOWN, 0, FILE_MISSING_GONE, GONE);
        }
        return pack(UNKNOWN, 0, FILE_MISSING_UNCHECKED, UNCHECKED);
    }
    if stop_reason == DISCONNECT || (stop_reason == STOP && item_stop_reason == CLOSING) {
        if reaped != 0 {
            return pack(INTERRUPTED, 1, 0, 0);
        }
        return pack(UNKNOWN, 0, NOT_REAPED, UNCHECKED);
    }
    if stop_reason == STOP {
        if item_stop_reason == STOP_TIMEOUT {
            return pack(TIMEOUT, 0, 0, 0);
        }
        return pack(STOPPED, 0, 0, 0);
    }
    if code == 0 {
        return pack(COMPLETED, 0, 0, 0);
    }
    pack(FAILED, 0, 0, 0)
}

// recordCommandEndError (l67) as restoreCommandEnd calls it (no failure text, folderHeld false):
// 0 nothing, else first part 1 exit code / 2 signal / 3 unknown signal, + 4 for notReaped
pub fn end_error_parts(failed: i64, has_code: i64, has_signal: i64, reaped: i64) -> i64 {
    let mut p = 0;
    if failed != 0 {
        if has_code != 0 {
            p = 1;
        } else if has_signal != 0 {
            p = 2;
        } else {
            p = 3;
        }
    }
    if reaped == 0 {
        p += 4;
    }
    p
}

// the `.slice(0, limit)` of recordOutputFileError (l56) / recordCommandEndError (l82): byte end of the first `limit`
// UTF-16 units; a pair cut in two is left out whole (KD-1)
pub fn error_cut(text: &str, limit: i64) -> i64 {
    let b = text.as_bytes();
    let mut n: i64 = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        if c < 128 || c >= 192 {
            let u: i64 = if c >= 240 { 2 } else { 1 };
            if u > limit - n {
                return k as i64;
            }
            n += u;
        }
        k += 1;
    }
    b.len() as i64
}

// markWorkerUnknown (l146)
pub fn worker_unknown(pid_present: i64, pid_gone: i64) -> i64 {
    if pid_present == 0 {
        return pack(UNKNOWN, 0, WORKER, UNCHECKED);
    }
    if pid_gone != 0 {
        return pack(UNKNOWN, 0, WORKER_GONE, GONE);
    }
    pack(UNKNOWN, 0, WORKER_UNCHECKED, UNCHECKED)
}

// runEndOf (contract.ts:241, LMAP-BJ reportframe, unchanged): ok 0, failed 1, timeout 2, stopped 3, interrupted 4, unknown 5
pub fn run_end_of(status: i64) -> i64 {
    if status == 1 {
        return 0;
    }
    if status == 2 {
        return 1;
    }
    if status == 3 {
        return 2;
    }
    if status == 4 {
        return 3;
    }
    if status == 5 {
        return 4;
    }
    5
}

// the B-253 run closing rule (l171-172): the end code endRunOnly writes, or -1 to leave the run
pub fn close_last_run(status: i64, has_run: i64, run_ended: i64) -> i64 {
    if has_run != 0 && run_ended == 0 && (status == UNKNOWN || status == INTERRUPTED) {
        return run_end_of(status);
    }
    -1
}

// the stale filter (l166): 1 per running non-write item, else 0
pub fn stale(status: &[i64], mode: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(status.len());
    for i in 0..status.len() {
        out.push((status[i] == RUNNING && mode[i] != WRITE) as i64);
    }
    out
}

// holdRestored (l155): its group code
pub fn hold_restored() -> i64 {
    G_RESTORED
}

// the notice filter and its three groups (l182-188): a group code per item, -1 for none
pub fn notice_groups(status: &[i64], mode: &[i64], delivered: &[i64], restart_queued: &[i64], restart_notice: &[i64],
                     interruption: &[i64], stale: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(status.len());
    for i in 0..status.len() {
        let s = status[i];
        let mut g = -1;
        if mode[i] != WRITE && s != RUNNING && delivered[i] == 0 && restart_queued[i] == 0 {
            let again = restart_notice[i] != 0 && if s == INTERRUPTED { interruption[i] != 0 } else { s == UNKNOWN };
            if stale[i] != 0 || again {
                g = if s == INTERRUPTED { G_INTERRUPTED } else if s == UNKNOWN { G_UNKNOWN } else { hold_restored() };
            }
        }
        out.push(g);
    }
    out
}

// the correction group (l194-195): 1 per item in it, else 0
pub fn correction_ids(status: &[i64], mode: &[i64], delivered: &[i64], corrected: &[i64], corr_delivered: &[i64], group: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(status.len());
    for i in 0..status.len() {
        out.push((mode[i] != WRITE && status[i] != RUNNING && delivered[i] != 0 && corrected[i] != 0 && corr_delivered[i] == 0
                  && group[i] < 0) as i64);
    }
    out
}

// the main-apply clear rule (l204): 1 per scheduled main apply not by user / auto, else 0
pub fn clear_main_apply(state: &[i64], by: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(state.len());
    for i in 0..state.len() {
        out.push((state[i] == SCHEDULED && by[i] != BY_USER && by[i] != BY_AUTO) as i64);
    }
    out
}

// the write op interrupt rule (l209-210): per op -1 keep, 0 was preparing, 1 was writing
pub fn interrupt_ops(stage: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(stage.len());
    for &s in stage {
        out.push(if s == OP_PREPARING { 0 } else if s == OP_WRITING { 1 } else { -1 });
    }
    out
}

// attemptLive (delegation-write.ts:906)
pub fn attempt_live(status: i64) -> bool {
    status == PREPARING || status == RUNNING
}

// the live attempts of a write item (l213): 1 per live attempt of a running item, else 0
pub fn live_attempts(item_status: i64, att_status: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(att_status.len());
    for i in 0..att_status.len() {
        out.push((item_status == RUNNING && attempt_live(att_status[i])) as i64);
    }
    out
}

// lastAttemptRun (runs.ts:122): the last run index with the attempt id, -1 for none
pub fn last_attempt_run(attempt_ids: &[String], id: &str) -> i64 {
    let mut k = attempt_ids.len();
    while k > 0 {
        k -= 1;
        if attempt_ids[k] == id {
            return k as i64;
        }
    }
    -1
}
