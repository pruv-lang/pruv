// Hand Rust: Lair dc75b4738 src/backend/sub-sessions.ts (runningLimitOf, hasOpenQuestion, isIdle, childWait) and
// src/backend/browser-wait.ts (hasOpenWait). The host computes the `deps` callbacks and passes them as bool /
// `Option<String>` params. root.pruv has the same types and fns in the same order.

// ---------------------------------------------------------------- rows (the string unions of the Lair types)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitState { Waiting, Returned, Closed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueState { Pending, Held, Waiting }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegStatus { Running, Completed, Failed, Timeout, Stopped, Interrupted, Unknown }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin { Tool, Direct }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanStatus { Pending, Approved, Dismissed, Superseded }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnStatus { Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown }

// a browser wait / a queued request: only the state is read
#[derive(Clone, Debug)]
pub struct Wait { pub state: WaitState }
#[derive(Clone, Debug)]
pub struct Queued { pub state: QueueState }
// `origin` None: the field is absent
#[derive(Clone, Debug)]
pub struct Deleg { pub status: DelegStatus, pub origin: Option<Origin> }
// `plan` None: the turn has no plan
#[derive(Clone, Debug)]
pub struct TurnRow { pub plan: Option<PlanStatus>, pub status: TurnStatus }

// ---------------------------------------------------------------- runningLimitOf
// SUB_SESSION_LIMITS.running (src/shared/sub-session-types.ts l9)
pub fn default_running_limit() -> i64 {
    3
}

// settings.subSessionRunning ?? SUB_SESSION_LIMITS.running (the setting is any number, so i64)
pub fn running_limit_of(setting: Option<i64>) -> i64 {
    match setting {
        Some(n) => n,
        None => default_running_limit(),
    }
}

// ---------------------------------------------------------------- hasOpenQuestion
// (turn?.asyncQuestions?.length ?? 0) > 0; async_questions is the array length (0 when absent)
pub fn has_open_question(has_turn: bool, async_questions: usize) -> bool {
    has_turn && async_questions > 0
}

// ---------------------------------------------------------------- hasOpenWait (browser-wait.ts)
// turn?.browser?.waits?.some(item => item.state === 'waiting') ?? false; the host passes [] when a link is absent
pub fn has_open_wait(waits: &[Wait]) -> bool {
    for w in waits {
        if w.state == WaitState::Waiting {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------- isIdle
// session.queue?.some(item => item.state === 'pending' || item.state === 'waiting')
fn queue_busy(queue: &[Queued]) -> bool {
    for q in queue {
        if q.state == QueueState::Pending || q.state == QueueState::Waiting {
            return true;
        }
    }
    false
}

// session.delegations?.some(item => item.status === 'running' && item.origin !== 'direct')
fn delegation_busy(delegs: &[Deleg]) -> bool {
    for d in delegs {
        let mut direct = false;
        match d.origin {
            Some(o) => direct = o == Origin::Direct,
            None => {}
        }
        if d.status == DelegStatus::Running && !direct {
            return true;
        }
    }
    false
}

// session.turns.some(turn => turn.plan?.status === 'pending' || turn.status === 'waiting-approval')
fn turn_blocked(turns: &[TurnRow]) -> bool {
    for t in turns {
        let mut pending = false;
        match t.plan {
            Some(p) => pending = p == PlanStatus::Pending,
            None => {}
        }
        if pending || t.status == TurnStatus::WaitingApproval {
            return true;
        }
    }
    false
}

// isIdle(session, deps): running / recovery_reserved / main_apply_reserved are the deps callbacks' answers; the last
// turn (turns.at(-1)) exists when turns is non-empty, last_questions / last_waits are its fields.
pub fn is_idle(running: bool, last_questions: usize, last_waits: &[Wait], queue: &[Queued],
               delegs: &[Deleg], turns: &[TurnRow], recovery_reserved: bool, main_apply_reserved: bool) -> bool {
    if running || has_open_question(!turns.is_empty(), last_questions) || has_open_wait(last_waits) {
        return false;
    }
    if queue_busy(queue) {
        return false;
    }
    if delegation_busy(delegs) {
        return false;
    }
    if turn_blocked(turns) {
        return false;
    }
    !recovery_reserved && !main_apply_reserved
}

// ---------------------------------------------------------------- childWait
// String.prototype.trim's set (WhiteSpace + LineTerminator, ECMA-262): TAB LF VT FF CR SP, U+00A0, U+1680,
// U+2000..U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF. The byte length of the one starting at k, else None.
fn space_at(s: &[u8], k: usize) -> Option<usize> {
    let b = s[k];
    if b == 32 || (b >= 9 && b <= 13) {
        return Some(1);
    }
    if b == 194 {
        if k + 1 < s.len() && s[k + 1] == 160 {
            return Some(2);
        }
        return None;
    }
    if k + 2 >= s.len() {
        return None;
    }
    let c = s[k + 1];
    let d = s[k + 2];
    if b == 225 {
        if c == 154 && d == 128 {
            return Some(3);
        }
        return None;
    }
    if b == 226 {
        if c == 128 && ((d >= 128 && d <= 138) || d == 168 || d == 169 || d == 175) {
            return Some(3);
        }
        if c == 129 && d == 159 {
            return Some(3);
        }
        return None;
    }
    if b == 227 {
        if c == 128 && d == 128 {
            return Some(3);
        }
        return None;
    }
    if b == 239 {
        if c == 187 && d == 191 {
            return Some(3);
        }
        return None;
    }
    None
}

// The byte length of the set member ending at k that starts at lo or later, else None.
fn space_before(s: &[u8], lo: usize, k: usize) -> Option<usize> {
    let b = s[k - 1];
    if b == 32 || (b >= 9 && b <= 13) {
        return Some(1);
    }
    if b < 128 {
        return None;
    }
    if k >= lo + 2 && b == 160 && s[k - 2] == 194 {
        return Some(2);
    }
    if k >= lo + 3 && space_at(s, k - 3) == Some(3) {
        return Some(3);
    }
    None
}

// deps.session(parentId)?.title.trim() || parentId: parent_title is the parent session's title (None: no such session)
pub fn child_wait_title(parent_id: &str, parent_title: &Option<String>) -> String {
    match parent_title {
        None => parent_id.to_string(),
        Some(t) => {
            let b = t.as_bytes();
            let mut lo = 0;
            while lo < b.len() {
                match space_at(b, lo) {
                    Some(w) => lo += w,
                    None => break,
                }
            }
            let mut hi = b.len();
            while hi > lo {
                match space_before(b, lo, hi) {
                    Some(w) => hi -= w,
                    None => break,
                }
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
