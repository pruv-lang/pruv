// LMAP-DT hand Rust: Lair 74dc1179 src/backend/session-delete-block.ts (deleteBlocker l6, keptFilesOf l24) with RUNNING
// (src/backend/requests/common.ts l13). The host passes its flags, the session's compactions / turns / delegations as
// parallel code slices and the four attachment lists laid out in order as ids + copy flags; texts, wire keys and the
// WireError stay on the host. root.pruv has the same fns in the same order. README.md has the code tables.
use std::collections::HashSet;

// ---------------------------------------------------------------- codes (fixed tables as fns)
// TurnStatus codes of bench/l3/subidle (LMAP-CZ): running 0, waiting-approval 1, stopping 2, completed 3, failed 4,
// interrupted 5, unknown 6. RUNNING = {'running', 'waiting-approval', 'stopping'}. Copied unchanged from LMAP-DN
// bench/l3/sesswait.
fn turn_running() -> i64 {
    0
}

fn turn_waiting_approval() -> i64 {
    1
}

fn turn_stopping() -> i64 {
    2
}

// Compaction status ['running', 'completed', 'failed', 'interrupted', 'unknown'] and delegation status ['running',
// 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown']: 'running' is 0 in both
fn compaction_running() -> i64 {
    0
}

fn delegation_running() -> i64 {
    0
}

// Compaction kind: absent 0, 'summary' 1
fn kind_summary() -> i64 {
    1
}

// Block codes (deleteBlocker's order): none 0, backup 1, importing 2, preparing 3, restartSummary 4,
// handoffSummary 5, compacting 6, running 7, delegation 8, pendingResult 9
fn block_none() -> i64 {
    0
}

fn block_backup() -> i64 {
    1
}

fn block_importing() -> i64 {
    2
}

fn block_preparing() -> i64 {
    3
}

fn block_restart_summary() -> i64 {
    4
}

fn block_handoff_summary() -> i64 {
    5
}

fn block_compacting() -> i64 {
    6
}

fn block_running() -> i64 {
    7
}

fn block_delegation() -> i64 {
    8
}

fn block_pending_result() -> i64 {
    9
}

// ---------------------------------------------------------------- RUNNING.has(status) (LMAP-DN, unchanged)
pub fn is_running(status: i64) -> bool {
    status == turn_running() || status == turn_waiting_approval() || status == turn_stopping()
}

// ---------------------------------------------------------------- deleteBlocker
// session.compactions?.find(item => item.status === 'running'): its index, -1 none
fn first_running_compaction(comp_status: &[i64]) -> i64 {
    let mut k = 0;
    while k < comp_status.len() {
        if comp_status[k] == compaction_running() {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// session.turns.some(turn => RUNNING.has(turn.status))
fn any_turn_running(turn_status: &[i64]) -> bool {
    let mut k = 0;
    while k < turn_status.len() {
        if is_running(turn_status[k]) {
            return true;
        }
        k += 1;
    }
    false
}

// (session.delegations ?? []).some(item => item.status === 'running')
fn any_delegation_running(deleg_status: &[i64]) -> bool {
    let mut k = 0;
    while k < deleg_status.len() {
        if deleg_status[k] == delegation_running() {
            return true;
        }
        k += 1;
    }
    false
}

pub fn delete_block(backing_up: i64, importing: i64, preparing: i64, comp_status: &[i64], comp_restart: &[i64],
                    comp_kind: &[i64], active: i64, turn_status: &[i64], deleg_status: &[i64], deleg_running_host: i64,
                    pending_result: i64) -> i64 {
    if backing_up != 0 {
        return block_backup();
    }
    if importing != 0 {
        return block_importing();
    }
    if preparing != 0 {
        return block_preparing();
    }
    let r = first_running_compaction(comp_status);
    if r >= 0 {
        if comp_restart[r as usize] != 0 {
            return block_restart_summary();
        }
        if comp_kind[r as usize] == kind_summary() {
            return block_handoff_summary();
        }
        return block_compacting();
    }
    if active != 0 || any_turn_running(turn_status) {
        return block_running();
    }
    if any_delegation_running(deleg_status) || deleg_running_host != 0 {
        return block_delegation();
    }
    if pending_result != 0 {
        return block_pending_result();
    }
    block_none()
}

// ---------------------------------------------------------------- keptFilesOf
// file.id.toLowerCase() as an ASCII fold (README KD-1) into the reused buffer: runs without A-Z are pushed as borrowed
// slices, each A-Z byte as its lower-case char
fn lower_into(mut buf: String, id: &str) -> String {
    buf.truncate(0);
    let b = id.as_bytes();
    let mut start = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c >= 65 && c <= 90 {
            buf.push_str(&id[start..k]);
            buf.push((c + 32) as char);
            start = k + 1;
        }
        k += 1;
    }
    buf.push_str(&id[start..]);
    buf
}

// The copy-mode attachments of turns, queue items, pendingAttachments and excludedScenes (the host lays the four lists
// out in that order), first seen per lower-case id: the indices of the kept files in first-seen order. A new key moves
// the buffer into the set and starts a fresh one.
pub fn kept_files(ids: &[String], copy: &[i64]) -> Vec<i64> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<i64> = Vec::new();
    let mut buf = String::new();
    let mut i = 0;
    while i < ids.len() {
        if copy[i] != 0 {
            buf = lower_into(buf, &ids[i]);
            if !seen.contains(buf.as_str()) {
                seen.insert(buf);
                out.push(i as i64);
                buf = String::new();
            }
        }
        i += 1;
    }
    out
}
