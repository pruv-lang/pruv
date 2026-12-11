// LMAP-XP hand Rust: Lair dc75b4738 src/backend/session-summary.ts `sessionSummary` (l29-83), the decision half (counts,
// workingSince, the five optional flags). The host assembles the record (SummaryParts, WireText) and copies the winning
// stamp. root.pruv has the same types and the same fns in the same order (LMAP-ADR shape).

// ---------------------------------------------------------------- types
// TurnStatus; the TS 'idle' (no turn) is `None`. A stored string outside the union is `Unknown` (host)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnStatus { Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueState { Pending, Held, Waiting }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompStatus { Running, Completed, Failed, Interrupted, Unknown }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegStatus { Running, Completed, Failed, Timeout, Stopped, Interrupted, Unknown }

// only `Command` is judged; a stored mode outside the union is any other variant (host)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegMode { Research, Generate, Command, Write, Check }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttnKind { Approval, Question, Failed, Unknown, Held, Result, Delegation, Plan, Checks, Schedule, Sync, Budget, BrowserWait }

#[derive(Clone, Debug)]
pub struct Comp {
    pub status: CompStatus,
    pub summary: bool,
    pub created_at: String,
}

#[derive(Clone, Debug)]
pub struct Deleg {
    pub status: DelegStatus,
    pub mode: DelegMode,
    pub created_at: String,
}

// the session's last request; `None` when it has none. async_questions is the array length (0 when absent)
#[derive(Clone, Debug)]
pub struct LastTurn {
    pub status: TurnStatus,
    pub created_at: String,
    pub async_questions: usize,
}

// path is '' when absent: the Lair rule tests the string for truthiness
#[derive(Clone, Debug)]
pub struct ChatFolder {
    pub made: bool,
    pub path: String,
}

// conflict: `sync === 'conflict'`
#[derive(Clone, Copy, Debug)]
pub struct Attn {
    pub kind: AttnKind,
    pub conflict: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowCounts {
    pub queued: usize,
    pub held: usize,
    pub compacting: bool,
    pub summarizing: bool,
    pub delegating: usize,
    pub delegating_commands: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marks {
    pub unread: bool,
    pub asking: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowFlags {
    pub unread: bool,
    pub asking: bool,
    pub chat_folder: bool,
    pub parent: bool,
    pub open_question: bool,
}

// where the earliest start is: the last turn, or an index into the compactions / delegations
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    LastTurn,
    Compaction(usize),
    Delegation(usize),
}

// ---------------------------------------------------------------- hasOpenQuestion
pub fn has_open_question(last: Option<&LastTurn>) -> bool {
    match last {
        Some(t) => t.async_questions > 0,
        None => false,
    }
}

// ---------------------------------------------------------------- counts
// Absent arrays are empty. Pending and Waiting both count as queued.
pub fn row_counts(queue: &[QueueState], comps: &[Comp], delegs: &[Deleg]) -> RowCounts {
    let mut held = 0;
    for &state in queue {
        if state == QueueState::Held {
            held += 1;
        }
    }
    let mut compacting = false;
    let mut summarizing = false;
    for item in comps {
        if item.status == CompStatus::Running {
            compacting = true;
            if item.summary {
                summarizing = true;
            }
        }
    }
    let mut delegating = 0;
    let mut commands = 0;
    for item in delegs {
        if item.status == DelegStatus::Running {
            delegating += 1;
            if item.mode == DelegMode::Command {
                commands += 1;
            }
        }
    }
    RowCounts { queued: queue.len() - held, held, compacting, summarizing, delegating,
                delegating_commands: commands }
}

// ---------------------------------------------------------------- workingSince
// JS `a < b` on ISO stamps as UTF-8 byte order (KD-1)
fn stamp_before(a: &str, b: &str) -> bool {
    a < b
}

// `at < current` against the stamp `best` names (none: true)
fn before_best(at: &str, best: Option<Since>, last: Option<&LastTurn>, comps: &[Comp], delegs: &[Deleg]) -> bool {
    match best {
        None => true,
        Some(b) => match b {
            Since::LastTurn => match last {
                Some(t) => stamp_before(at, &t.created_at),
                None => true,
            },
            Since::Compaction(j) => stamp_before(at, &comps[j].created_at),
            Since::Delegation(j) => stamp_before(at, &delegs[j].created_at),
        },
    }
}

// The earliest start among the running / stopping last turn, running compactions and running delegations (first wins a
// tie). The host copies that stamp.
pub fn working_since(last: Option<&LastTurn>, comps: &[Comp], delegs: &[Deleg]) -> Option<Since> {
    let mut best = None;
    if let Some(t) = last {
        if t.status == TurnStatus::Running || t.status == TurnStatus::Stopping {
            best = Some(Since::LastTurn);
        }
    }
    for (c, item) in comps.iter().enumerate() {
        if item.status == CompStatus::Running && before_best(&item.created_at, best, last, comps, delegs) {
            best = Some(Since::Compaction(c));
        }
    }
    for (d, item) in delegs.iter().enumerate() {
        if item.status == DelegStatus::Running && before_best(&item.created_at, best, last, comps, delegs) {
            best = Some(Since::Delegation(d));
        }
    }
    best
}

// ---------------------------------------------------------------- flags
// unread: a result / failed / unknown item or a sync conflict; asking: a question item. One walk, it stops once both
// are found.
fn attention_marks(attn: &[Attn]) -> Marks {
    let mut unread = false;
    let mut asking = false;
    for item in attn {
        if item.kind == AttnKind::Result || item.kind == AttnKind::Failed || item.kind == AttnKind::Unknown
            || (item.kind == AttnKind::Sync && item.conflict) {
            unread = true;
        } else if item.kind == AttnKind::Question {
            asking = true;
        }
        if unread && asking {
            return Marks { unread: true, asking: true };
        }
    }
    Marks { unread, asking }
}

// The record's optional flags: unread, asking, chatFolderPath (`chatFolder?.made && path && path === projectPath`),
// parentId (`parent && parts.parentLive`), openQuestion (`hasOpenQuestion(turns.at(-1)) && !parts.running`).
pub fn row_flags(attn: &[Attn], chat_folder: Option<&ChatFolder>, project_path: &str, has_parent: bool,
                 parent_live: bool, last: Option<&LastTurn>, running: bool) -> RowFlags {
    let marks = attention_marks(attn);
    let mut folder = false;
    if let Some(f) = chat_folder {
        folder = f.made && !f.path.is_empty() && f.path == project_path;
    }
    RowFlags {
        unread: marks.unread,
        asking: marks.asking,
        chat_folder: folder,
        parent: has_parent && parent_live,
        open_question: has_open_question(last) && !running,
    }
}
