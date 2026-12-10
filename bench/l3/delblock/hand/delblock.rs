// LMAP-DT / LMAP-ABM hand Rust: Lair dc75b4738 src/backend/session-delete-block.ts (deleteBlocker l6, keptFilesOf l41)
// with RUNNING (src/backend/requests/common.ts l13). The host passes its flags, the session's compactions / turns /
// delegations and the four attachment lists laid out in order as one list; texts, wire keys and the WireError stay on
// the host. root.pruv has the same types and fns in the same order.
use std::collections::HashSet;

// ---------------------------------------------------------------- types
/// Turn status (the order of bench/l3/subidle). Copied from bench/l3/sesswait (LMAP-ABL).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TurnStatus { Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompStatus { Running, Completed, Failed, Interrupted, Unknown }

/// `kind?: 'summary'`
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompKind { Summary }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DelegStatus { Running, Completed, Failed, Timeout, Stopped, Interrupted, Unknown }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Reference, Copy }

/// Why a session cannot be deleted now, in deleteBlocker's order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeleteBlock { Backup, Importing, Preparing, RestartSummary, HandoffSummary, Compacting, Running, Delegation, PendingResult }

/// The host's flags; `delegation_running` and `pending_result` are the answers of its two callbacks.
#[derive(Clone, Copy, Debug)]
pub struct DeleteState { pub backing_up: bool, pub importing: bool, pub preparing: bool, pub active: bool, pub delegation_running: bool, pub pending_result: bool }

#[derive(Clone, Copy, Debug)]
pub struct Compaction { pub status: CompStatus, pub restart: bool, pub kind: Option<CompKind> }

#[derive(Clone, Copy, Debug)]
pub struct Turn { pub status: TurnStatus }

#[derive(Clone, Copy, Debug)]
pub struct Delegation { pub status: DelegStatus }

#[derive(Clone, Debug)]
pub struct Attachment { pub id: String, pub mode: Mode }

// ---------------------------------------------------------------- RUNNING.has(status) (bench/l3/sesswait, unchanged)
pub fn is_running(status: TurnStatus) -> bool {
    status == TurnStatus::Running || status == TurnStatus::WaitingApproval || status == TurnStatus::Stopping
}

// ---------------------------------------------------------------- deleteBlocker
// session.compactions?.find(item => item.status === 'running'): its index
fn first_running_compaction(compactions: &[Compaction]) -> Option<usize> {
    let n = compactions.len();
    let mut i = 0;
    while i < n {
        if compactions[i].status == CompStatus::Running {
            return Some(i);
        }
        i += 1;
    }
    None
}

// session.turns.some(turn => RUNNING.has(turn.status))
fn any_turn_running(turns: &[Turn]) -> bool {
    let n = turns.len();
    let mut i = 0;
    while i < n {
        if is_running(turns[i].status) {
            return true;
        }
        i += 1;
    }
    false
}

// (session.delegations ?? []).some(item => item.status === 'running')
fn any_delegation_running(delegations: &[Delegation]) -> bool {
    let n = delegations.len();
    let mut i = 0;
    while i < n {
        if delegations[i].status == DelegStatus::Running {
            return true;
        }
        i += 1;
    }
    false
}

pub fn delete_block(state: DeleteState, compactions: &[Compaction], turns: &[Turn], delegations: &[Delegation]) -> Option<DeleteBlock> {
    if state.backing_up {
        return Some(DeleteBlock::Backup);
    }
    if state.importing {
        return Some(DeleteBlock::Importing);
    }
    if state.preparing {
        return Some(DeleteBlock::Preparing);
    }
    match first_running_compaction(compactions) {
        Some(r) => {
            if compactions[r].restart {
                return Some(DeleteBlock::RestartSummary);
            }
            match compactions[r].kind {
                Some(k) => {
                    if k == CompKind::Summary {
                        return Some(DeleteBlock::HandoffSummary);
                    }
                }
                None => {}
            }
            return Some(DeleteBlock::Compacting);
        }
        None => {}
    }
    if state.active || any_turn_running(turns) {
        return Some(DeleteBlock::Running);
    }
    if any_delegation_running(delegations) || state.delegation_running {
        return Some(DeleteBlock::Delegation);
    }
    if state.pending_result {
        return Some(DeleteBlock::PendingResult);
    }
    None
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
pub fn kept_files(files: &[Attachment]) -> Vec<usize> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<usize> = Vec::new();
    let mut buf = String::new();
    let n = files.len();
    let mut i = 0;
    while i < n {
        let f = &files[i];
        if f.mode == Mode::Copy {
            buf = lower_into(buf, &f.id);
            if !seen.contains(buf.as_str()) {
                seen.insert(buf);
                out.push(i);
                buf = String::new();
            }
        }
        i += 1;
    }
    out
}
