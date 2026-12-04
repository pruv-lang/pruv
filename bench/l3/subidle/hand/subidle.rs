// LMAP-CZ hand Rust: Lair a5814a70 src/backend/sub-sessions.ts (runningLimitOf, hasOpenQuestion, isIdle, childWait) and
// src/backend/browser-wait.ts (hasOpenWait). The host computes the `deps` callbacks and passes them as bool /
// `Option<String>` params; string-union states are i64 codes (the fns below). root.pruv has the same fns in the same order.

// ---------------------------------------------------------------- codes (fixed tables as fns)
// SUB_SESSION_LIMITS.running (src/shared/sub-session-types.ts l9)
pub fn default_running_limit() -> i64 {
    3
}

// BROWSER_WAIT_STATES ['waiting', 'returned', 'closed']: 'waiting'
fn wait_waiting() -> i64 {
    0
}

// QueuedRequest state 'pending' | 'held' | 'waiting': 'pending' and 'waiting'
fn queue_pending() -> i64 {
    0
}

fn queue_waiting() -> i64 {
    2
}

// DelegationStatus ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown']: 'running'
fn delegation_running() -> i64 {
    0
}

// Delegation origin: tool 0, direct 1, absent -1
fn origin_direct() -> i64 {
    1
}

// PlanStatus ['pending', 'approved', 'dismissed', 'superseded'] (no plan -1): 'pending'
fn plan_pending() -> i64 {
    0
}

// TurnStatus ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown']: 'waiting-approval'
fn turn_waiting_approval() -> i64 {
    1
}

// ---------------------------------------------------------------- runningLimitOf
// settings.subSessionRunning ?? SUB_SESSION_LIMITS.running
pub fn running_limit_of(setting: Option<i64>) -> i64 {
    match setting {
        Some(n) => n,
        None => default_running_limit(),
    }
}

// ---------------------------------------------------------------- hasOpenQuestion
// (turn?.asyncQuestions?.length ?? 0) > 0; async_questions is the array length (0 when absent)
pub fn has_open_question(has_turn: bool, async_questions: i64) -> bool {
    has_turn && async_questions > 0
}

// ---------------------------------------------------------------- hasOpenWait (browser-wait.ts)
// turn?.browser?.waits?.some(item => item.state === 'waiting') ?? false; the host passes [] when a link is absent
pub fn has_open_wait(wait_state: &[i64]) -> bool {
    for &s in wait_state {
        if s == wait_waiting() {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------- isIdle
// session.queue?.some(item => item.state === 'pending' || item.state === 'waiting')
fn queue_busy(queue: &[i64]) -> bool {
    for &s in queue {
        if s == queue_pending() || s == queue_waiting() {
            return true;
        }
    }
    false
}

// session.delegations?.some(item => item.status === 'running' && item.origin !== 'direct')
fn delegation_busy(status: &[i64], origin: &[i64]) -> bool {
    for k in 0..status.len() {
        if status[k] == delegation_running() && origin[k] != origin_direct() {
            return true;
        }
    }
    false
}

// session.turns.some(turn => turn.plan?.status === 'pending' || turn.status === 'waiting-approval')
fn turn_blocked(plan_status: &[i64], turn_status: &[i64]) -> bool {
    for k in 0..turn_status.len() {
        if plan_status[k] == plan_pending() || turn_status[k] == turn_waiting_approval() {
            return true;
        }
    }
    false
}

// isIdle(session, deps): running / recovery_reserved / main_apply_reserved are the deps callbacks' answers; the last
// turn (turns.at(-1)) exists when turn_status is non-empty, last_questions / last_waits are its fields.
pub fn is_idle(running: bool, last_questions: i64, last_waits: &[i64], queue: &[i64], deleg_status: &[i64],
               deleg_origin: &[i64], plan_status: &[i64], turn_status: &[i64], recovery_reserved: bool,
               main_apply_reserved: bool) -> bool {
    if running || has_open_question(!turn_status.is_empty(), last_questions) || has_open_wait(last_waits) {
        return false;
    }
    if queue_busy(queue) {
        return false;
    }
    if delegation_busy(deleg_status, deleg_origin) {
        return false;
    }
    if turn_blocked(plan_status, turn_status) {
        return false;
    }
    !recovery_reserved && !main_apply_reserved
}

// ---------------------------------------------------------------- childWait
// String.prototype.trim's set (WhiteSpace + LineTerminator, ECMA-262): TAB LF VT FF CR SP, U+00A0, U+1680,
// U+2000..U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF. The byte length of the one starting at k, else 0.
fn space_at(s: &[u8], k: usize) -> usize {
    let b = s[k];
    if b == 32 || (9..=13).contains(&b) {
        return 1;
    }
    if b == 194 {
        return if k + 1 < s.len() && s[k + 1] == 160 { 2 } else { 0 };
    }
    if k + 2 >= s.len() {
        return 0;
    }
    let (c, d) = (s[k + 1], s[k + 2]);
    match b {
        225 => if c == 154 && d == 128 { 3 } else { 0 },
        226 => if c == 128 && ((128..=138).contains(&d) || d == 168 || d == 169 || d == 175) { 3 }
               else if c == 129 && d == 159 { 3 } else { 0 },
        227 => if c == 128 && d == 128 { 3 } else { 0 },
        239 => if c == 187 && d == 191 { 3 } else { 0 },
        _ => 0,
    }
}

// The byte length of the set member ending at k that starts at lo or later, else 0.
fn space_before(s: &[u8], lo: usize, k: usize) -> usize {
    let b = s[k - 1];
    if b == 32 || (9..=13).contains(&b) {
        return 1;
    }
    if b < 128 {
        return 0;
    }
    if k >= lo + 2 && b == 160 && s[k - 2] == 194 {
        return 2;
    }
    if k >= lo + 3 && space_at(s, k - 3) == 3 {
        return 3;
    }
    0
}

// deps.session(parentId)?.title.trim() || parentId: parent_title is the parent session's title (None: no such session)
pub fn child_wait_title(parent_id: &str, parent_title: &Option<String>) -> String {
    match parent_title {
        None => parent_id.to_string(),
        Some(t) => {
            let b = t.as_bytes();
            let mut lo = 0;
            while lo < b.len() {
                let w = space_at(b, lo);
                if w == 0 {
                    break;
                }
                lo += w;
            }
            let mut hi = b.len();
            while hi > lo {
                let w = space_before(b, lo, hi);
                if w == 0 {
                    break;
                }
                hi -= w;
            }
            // the set members are whole code points, so lo and hi are always char boundaries (kept as a check)
            if hi > lo && t.is_char_boundary(lo) && t.is_char_boundary(hi) {
                return t[lo..hi].to_string();
            }
            parent_id.to_string()
        }
    }
}

// waitingFor.sessionId: the parent id (child.parent!.sessionId, the host's precondition)
pub fn child_wait_session_id(parent_id: &str) -> String {
    parent_id.to_string()
}

// waitingFor.children
pub fn child_wait_children() -> bool {
    true
}

pub struct ChildWait { pub session_id: String, pub title: String, pub children: bool }

// childWait(child, deps) as one record
pub fn child_wait(parent_id: &str, parent_title: &Option<String>) -> ChildWait {
    ChildWait { session_id: child_wait_session_id(parent_id), title: child_wait_title(parent_id, parent_title),
        children: child_wait_children() }
}
