// LMAP-DN / LMAP-ABL hand Rust: Lair dc75b4738 src/backend/pending-approval.ts (livePending, waitingKind) with RUNNING
// (src/backend/requests/common.ts l13), and src/backend/session-run.ts (sessionRunOf) with ATTACHMENTS_PER_REQUEST and
// SESSION_RUN_BLOCK_CODES (src/shared/session-run.ts l7, l15). The host passes the last turn's status (None: no turn)
// and its approvals; texts and wire keys stay on the host. root.pruv has the same types and fns in the same order.

// ---------------------------------------------------------------- types
/// Turn status (the order of bench/l3/subidle).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TurnStatus { Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApprovalStatus { Pending, Accepted, Declined, Expired }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApprovalKind { Command, FileChange, Question, Elicitation, BrowserOrigin, BrowserHandoff, BrowserAction, McpTool, AppAction }

#[derive(Clone, Copy, Debug)]
pub struct Approval { pub status: ApprovalStatus, pub kind: ApprovalKind }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TerminalState { Working, Waiting, Asking, Ended }

/// An engine terminal; `state` is None when the field is absent.
#[derive(Clone, Copy, Debug)]
pub struct Terminal { pub state: Option<TerminalState> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WaitingKind { Approval, Question }

/// The order of SESSION_RUN_BLOCK_CODES.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunBlock { Foreign, RestartRequired, Folder, EngineRetired, EngineUnknown, ResultUnknown, Ending, Storage }

// ---------------------------------------------------------------- ATTACHMENTS_PER_REQUEST
pub fn attachments_per_request() -> usize {
    16
}

// ---------------------------------------------------------------- RUNNING.has(status)
pub fn is_running(status: TurnStatus) -> bool {
    status == TurnStatus::Running || status == TurnStatus::WaitingApproval || status == TurnStatus::Stopping
}

// ---------------------------------------------------------------- livePending
// The index of the first pending approval of a running last turn.
pub fn live_pending(last: Option<TurnStatus>, approvals: &[Approval]) -> Option<usize> {
    match last {
        None => {
            return None;
        }
        Some(s) => {
            if !is_running(s) {
                return None;
            }
        }
    }
    let n = approvals.len();
    let mut i = 0;
    while i < n {
        if approvals[i].status == ApprovalStatus::Pending {
            return Some(i);
        }
        i += 1;
    }
    None
}

// ---------------------------------------------------------------- waitingKind
pub fn waiting_kind(terminal: Option<Terminal>, last: Option<TurnStatus>, approvals: &[Approval]) -> Option<WaitingKind> {
    match terminal {
        Some(t) => {
            match t.state {
                Some(s) => {
                    if s == TerminalState::Asking {
                        return Some(WaitingKind::Approval);
                    }
                }
                None => {}
            }
            return None;
        }
        None => {}
    }
    match live_pending(last, approvals) {
        None => {
            return None;
        }
        Some(i) => {
            let kind = approvals[i].kind;
            if kind == ApprovalKind::Elicitation || kind == ApprovalKind::Question {
                return Some(WaitingKind::Question);
            }
            return Some(WaitingKind::Approval);
        }
    }
}

// ---------------------------------------------------------------- sessionRunOf
// input.locked ?? (input.ending ? ending : undefined) ?? (input.storageError ? storage : undefined)
pub fn run_block(locked: Option<RunBlock>, ending: bool, storage_error_empty: bool) -> Option<RunBlock> {
    match locked {
        Some(b) => {
            return Some(b);
        }
        None => {}
    }
    if ending {
        return Some(RunBlock::Ending);
    }
    if !storage_error_empty {
        return Some(RunBlock::Storage);
    }
    None
}

// Math.max(0, ATTACHMENTS_PER_REQUEST - input.pending)
pub fn attach_slots(pending: i64) -> i64 {
    let left = attachments_per_request() as i64 - pending;
    if left < 0 {
        return 0;
    }
    left
}
