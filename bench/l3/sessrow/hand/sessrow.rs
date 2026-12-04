// LMAP-DR hand Rust: Lair 74dc1179 src/backend/session-summary.ts `sessionSummary` (l27-79), the decision half (counts,
// workingSince, the five optional flags). The host assembles the record (SummaryParts, WireText) and copies the winning
// stamp; string-union fields are i64 codes (the fns below). root.pruv has the same fns in the same order.
// `has_open_question` is copied unchanged from bench/l3/subidle/hand/subidle.rs (LMAP-CZ).

// ---------------------------------------------------------------- codes (fixed tables as fns)
// TurnStatus ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'] (subidle
// table) and 'idle' 7 (no turn)
fn turn_running() -> i64 {
    0
}

fn turn_stopping() -> i64 {
    2
}

pub fn turn_idle() -> i64 {
    7
}

// Compaction status ['running', 'completed', 'failed', 'interrupted', 'unknown']: 'running'
fn compaction_running() -> i64 {
    0
}

// Compaction kind: absent 0, 'summary' 1
fn kind_summary() -> i64 {
    1
}

// DelegationStatus (subidle table): 'running'
fn delegation_running() -> i64 {
    0
}

// DelegationMode ['research', 'generate', 'command', 'write', 'check']: 'command'
fn mode_command() -> i64 {
    2
}

// AttentionItem kind (src/shared/attention.ts l12 order)
fn attn_question() -> i64 {
    1
}

fn attn_failed() -> i64 {
    2
}

fn attn_unknown() -> i64 {
    3
}

fn attn_result() -> i64 {
    5
}

fn attn_sync() -> i64 {
    10
}

// row_flags bits
pub fn bit_unread() -> i64 {
    1
}

pub fn bit_asking() -> i64 {
    2
}

pub fn bit_chat_folder() -> i64 {
    4
}

pub fn bit_parent() -> i64 {
    8
}

pub fn bit_open_question() -> i64 {
    16
}

// ---------------------------------------------------------------- hasOpenQuestion (copied from bench/l3/subidle)
pub fn has_open_question(has_turn: bool, async_questions: i64) -> bool {
    has_turn && async_questions > 0
}

// ---------------------------------------------------------------- counts
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowCounts {
    pub queued: i64,
    pub held: i64,
    pub compacting: bool,
    pub summarizing: bool,
    pub delegating: i64,
    pub delegating_commands: i64,
}

pub fn row_counts(queue_held: &[i64], comp_status: &[i64], comp_kind: &[i64], deleg_status: &[i64],
                  deleg_mode: &[i64]) -> RowCounts {
    let mut held = 0;
    for &h in queue_held {
        if h == 1 {
            held += 1;
        }
    }
    let mut compacting = false;
    let mut summarizing = false;
    for c in 0..comp_status.len() {
        if comp_status[c] == compaction_running() {
            compacting = true;
            if comp_kind[c] == kind_summary() {
                summarizing = true;
            }
        }
    }
    let mut delegating = 0;
    let mut commands = 0;
    for d in 0..deleg_status.len() {
        if deleg_status[d] == delegation_running() {
            delegating += 1;
            if deleg_mode[d] == mode_command() {
                commands += 1;
            }
        }
    }
    RowCounts { queued: queue_held.len() as i64 - held, held, compacting, summarizing, delegating,
                delegating_commands: commands }
}

// ---------------------------------------------------------------- workingSince
// JS `a < b` on ISO stamps as UTF-8 byte order (KD-1); a byte loop, the same as root.pruv (no text ordering op there)
fn stamp_before(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let n = a.len().min(b.len());
    for k in 0..n {
        if a[k] != b[k] {
            return a[k] < b[k];
        }
    }
    a.len() < b.len()
}

fn before_best(at: &str, best: i64, last_created_at: &str, comp_created_at: &[String], deleg_created_at: &[String])
               -> bool {
    if best == -1 {
        return true;
    }
    if best == 0 {
        return stamp_before(at, last_created_at);
    }
    let nc = comp_created_at.len() as i64;
    if best <= nc {
        return stamp_before(at, &comp_created_at[(best - 1) as usize]);
    }
    stamp_before(at, &deleg_created_at[(best - 1 - nc) as usize])
}

// -1 none, 0 the last turn, 1 + j compaction j, 1 + len(comp) + j delegation j
pub fn working_since(last_status: i64, last_created_at: &str, comp_status: &[i64], comp_created_at: &[String],
                     deleg_status: &[i64], deleg_created_at: &[String]) -> i64 {
    let mut best = -1;
    if last_status == turn_running() || last_status == turn_stopping() {
        best = 0;
    }
    for c in 0..comp_status.len() {
        if comp_status[c] == compaction_running()
            && before_best(&comp_created_at[c], best, last_created_at, comp_created_at, deleg_created_at) {
            best = 1 + c as i64;
        }
    }
    let nc = comp_status.len() as i64;
    for d in 0..deleg_status.len() {
        if deleg_status[d] == delegation_running()
            && before_best(&deleg_created_at[d], best, last_created_at, comp_created_at, deleg_created_at) {
            best = 1 + nc + d as i64;
        }
    }
    best
}

// ---------------------------------------------------------------- flags
fn attention_bits(attention_kind: &[i64], attention_conflict: &[i64]) -> i64 {
    let mut unread = false;
    let mut asking = false;
    for k in 0..attention_kind.len() {
        let kind = attention_kind[k];
        if kind == attn_result() || kind == attn_failed() || kind == attn_unknown()
            || (kind == attn_sync() && attention_conflict[k] == 1) {
            unread = true;
        } else if kind == attn_question() {
            asking = true;
        }
        if unread && asking {
            return 3;
        }
    }
    let mut bits = 0;
    if unread {
        bits += bit_unread();
    }
    if asking {
        bits += bit_asking();
    }
    bits
}

pub fn row_flags(attention_kind: &[i64], attention_conflict: &[i64], chat_folder_made: bool, chat_folder_path: &str,
                 project_path: &str, has_parent: bool, parent_live: bool, has_turn: bool, async_questions: i64,
                 running: bool) -> i64 {
    let mut bits = attention_bits(attention_kind, attention_conflict);
    if chat_folder_made && !chat_folder_path.is_empty() && chat_folder_path == project_path {
        bits += bit_chat_folder();
    }
    if has_parent && parent_live {
        bits += bit_parent();
    }
    if has_open_question(has_turn, async_questions) && !running {
        bits += bit_open_question();
    }
    bits
}
