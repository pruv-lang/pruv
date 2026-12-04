// LMAP-DN hand Rust: Lair 2b94c19e src/backend/pending-approval.ts (livePending, waitingKind) with RUNNING
// (src/backend/requests/common.ts l13), and src/backend/session-run.ts (sessionRunOf) with ATTACHMENTS_PER_REQUEST and
// SESSION_RUN_BLOCK_CODES (src/shared/session-run.ts l7, l15). The host passes the last turn's status (-1 no turn) and
// its approvals as parallel status / kind code slices; texts and wire keys stay on the host. root.pruv has the same fns
// in the same order.

// ---------------------------------------------------------------- codes (fixed tables as fns)
// TurnStatus codes of bench/l3/subidle (LMAP-CZ): running 0, waiting-approval 1, stopping 2, completed 3, failed 4,
// interrupted 5, unknown 6. RUNNING = {'running', 'waiting-approval', 'stopping'}.
fn turn_running() -> i64 {
    0
}

fn turn_waiting_approval() -> i64 {
    1
}

fn turn_stopping() -> i64 {
    2
}

// Approval status ['pending', 'accepted', 'declined', 'expired']: 'pending'
fn approval_pending() -> i64 {
    0
}

// Approval kind ['command', 'file-change', 'question', 'elicitation', 'browser-origin', 'browser-handoff',
// 'browser-action', 'mcp-tool', 'app-action']: 'question' and 'elicitation'
fn kind_question() -> i64 {
    2
}

fn kind_elicitation() -> i64 {
    3
}

// waitingKind result: undefined 0, 'approval' 1, 'question' 2
fn wait_none() -> i64 {
    0
}

fn wait_approval() -> i64 {
    1
}

fn wait_question() -> i64 {
    2
}

// ATTACHMENTS_PER_REQUEST (src/shared/session-run.ts l7)
pub fn attachments_per_request() -> i64 {
    16
}

// SESSION_RUN_BLOCK_CODES (src/shared/session-run.ts l15): foreign 0, restart-required 1, folder 2, engine-retired 3,
// engine-unknown 4, result-unknown 5, ending 6, storage 7; no block -1
pub fn block_code_count() -> i64 {
    8
}

fn block_ending() -> i64 {
    6
}

fn block_storage() -> i64 {
    7
}

fn block_none() -> i64 {
    -1
}

// ---------------------------------------------------------------- RUNNING.has(status)
pub fn is_running(status: i64) -> bool {
    status == turn_running() || status == turn_waiting_approval() || status == turn_stopping()
}

// ---------------------------------------------------------------- livePending
// last && RUNNING.has(last.status) ? last.approvals?.find(item => item.status === 'pending') : undefined
// The index of that approval (-1 none); last_status -1 is "no turn".
pub fn live_pending(last_status: i64, approval_status: &[i64]) -> i64 {
    if last_status < 0 || !is_running(last_status) {
        return -1;
    }
    let mut k = 0;
    while k < approval_status.len() {
        if approval_status[k] == approval_pending() {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// ---------------------------------------------------------------- waitingKind
pub fn waiting_kind(has_terminal: i64, terminal_asking: i64, last_status: i64, approval_status: &[i64],
                    approval_kind: &[i64]) -> i64 {
    if has_terminal != 0 {
        if terminal_asking != 0 {
            return wait_approval();
        }
        return wait_none();
    }
    let i = live_pending(last_status, approval_status);
    if i < 0 {
        return wait_none();
    }
    let kind = approval_kind[i as usize];
    if kind == kind_elicitation() || kind == kind_question() {
        return wait_question();
    }
    wait_approval()
}

// ---------------------------------------------------------------- sessionRunOf
// input.locked ?? (input.ending ? ending : undefined) ?? (input.storageError ? storage : undefined), as a code
pub fn run_block(locked_code: i64, ending: i64, storage_error_empty: i64) -> i64 {
    if locked_code >= 0 {
        return locked_code;
    }
    if ending != 0 {
        return block_ending();
    }
    if storage_error_empty == 0 {
        return block_storage();
    }
    block_none()
}

// Math.max(0, ATTACHMENTS_PER_REQUEST - input.pending)
pub fn attach_slots(pending: i64) -> i64 {
    let left = attachments_per_request() - pending;
    if left < 0 {
        return 0;
    }
    left
}
