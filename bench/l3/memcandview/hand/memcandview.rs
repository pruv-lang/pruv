
#[path = "memtext.rs"]
mod memtext;
#[path = "memsimilar.rs"]
mod memsimilar;
use memtext::normalize_memory_text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope { Global, Project, Session }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked { UnsavedResult, Temporary, SessionOff }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandidateState { Saved, Dismissed, Duplicate, Pending }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason { Sensitive, Scope, Limit }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionKind { Undecided, Rules, Auto, Manual, Dismissed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edited { AtSave, Later }

#[derive(Clone)]
pub struct MemRow {
    pub scope: Scope,
    pub project_id: Option<String>,
    pub session_id: Option<String>,
    pub text: String,
    pub end_ms: Option<i64>,
}
pub struct BlockFacts {
    pub result_unsaved: bool,
    pub persistence_error: bool,
    pub temporary: bool,
    pub memory_off: bool,
}
pub struct SkipFacts {
    pub sensitive: bool,
    pub scope: Scope,
    pub project_exists: bool,
    pub chars: u32,
    pub used: u32,
    pub item_limit: u32,
    pub scope_limit: u32,
}
pub struct ViewFacts {
    pub blocked: Option<Blocked>,
    pub decision: DecisionKind,
    pub rule: bool,
    pub candidate_text: String,
    pub saved_text: Option<String>,
    pub current_text: Option<String>,
    pub revision_equal: bool,
    pub current_end: Option<i64>,
    pub candidate_end: Option<i64>,
    pub now: i64,
    pub same_count: u32,
    pub same_end: Option<i64>,
    pub similar_end: Option<i64>,
    pub auto_save: bool,
    pub skipped: Option<SkipReason>,
    pub next_expiry: Option<i64>,
}
pub struct CandidateView {
    pub state: CandidateState,
    pub blocked: Option<Blocked>,
    pub shown_text: Option<String>,
    pub edited: Option<Edited>,
    pub undoable: Option<bool>,
    pub removed: Option<bool>,
    pub expired: Option<bool>,
    pub changes_at: Option<i64>,
    pub auto_skipped: Option<SkipReason>,
}

pub fn candidate_owner(scope: Scope, session_id: &str, project_id: &Option<String>) -> Option<String> {
    match scope {
        Scope::Global => None,
        Scope::Project => project_id.clone(),
        Scope::Session => Some(session_id.to_owned()),
    }
}

pub fn usage_key(scope: Scope, session_id: &str, project_id: &Option<String>) -> String {
    let mut key = match scope {
        Scope::Global => String::from("global:"),
        Scope::Project => String::from("project:"),
        Scope::Session => String::from("session:"),
    };
    if let Some(owner) = candidate_owner(scope, session_id, project_id) {
        key.push_str(&owner);
    }
    key
}

pub fn same_in(rows: &[MemRow], scope: Scope, owner: &Option<String>, text: &str) -> Vec<u32> {
    let wanted = normalize_memory_text(text);
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if row.scope != scope { continue; }
        let same_owner = match scope {
            Scope::Global => true,
            Scope::Project => &row.project_id == owner,
            Scope::Session => &row.session_id == owner,
        };
        if same_owner && row.text.len() as u64 <= 549755813888 && normalize_memory_text(&row.text) == wanted {
            out.push(i as u32);
        }
    }
    out
}

pub fn last_end(ends: &[Option<i64>]) -> Option<i64> {
    let mut last = None;
    for &end in ends {
        let at = end?;
        if last.is_none_or(|previous| at > previous) {
            last = Some(at);
        }
    }
    last
}

pub fn earlier(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (None, _) => b,
        (_, None) => a,
        (Some(x), Some(y)) => Some(if y < x { y } else { x }),
    }
}

pub fn similar_clip(s: &str) -> String {
    let mut out = String::with_capacity(s.len().min(483));
    let mut count = 0usize;
    for c in s.chars() {
        if count == 120 {
            out.push('…');
            break;
        }
        out.push(c);
        count += 1;
    }
    out
}

pub fn candidate_blocked(f: &BlockFacts) -> Option<Blocked> {
    if f.result_unsaved || f.persistence_error { return Some(Blocked::UnsavedResult); }
    if f.temporary { return Some(Blocked::Temporary); }
    if f.memory_off { return Some(Blocked::SessionOff); }
    None
}

fn expired(end: Option<i64>, now: i64) -> bool {
    end.is_some_and(|at| at <= now)
}

pub fn candidate_state(f: &ViewFacts) -> CandidateView {
    let mut view = CandidateView {
        state: CandidateState::Pending, blocked: f.blocked, shown_text: None,
        edited: None, undoable: None, removed: None, expired: None, changes_at: None,
        auto_skipped: None,
    };
    if f.decision == DecisionKind::Rules {
        view.state = CandidateState::Saved;
        view.undoable = Some(false);
        if let Some(text) = &f.saved_text {
            if normalize_memory_text(text) != normalize_memory_text(&f.candidate_text) {
                view.shown_text = Some(text.clone());
                view.edited = Some(Edited::AtSave);
            }
        }
        return view;
    }
    if f.decision == DecisionKind::Auto || f.decision == DecisionKind::Manual {
        view.state = CandidateState::Saved;
        view.undoable = Some(f.decision == DecisionKind::Auto && f.current_text.is_some() && f.revision_equal);
        if let Some(text) = &f.current_text {
            let current = normalize_memory_text(text);
            if current != normalize_memory_text(&f.candidate_text) {
                let later = f.saved_text.as_ref().is_some_and(|saved| normalize_memory_text(saved) != current);
                view.shown_text = Some(text.clone());
                view.edited = Some(if later { Edited::Later } else { Edited::AtSave });
            }
            if expired(f.current_end, f.now) {
                view.expired = Some(true);
            } else {
                view.changes_at = f.current_end;
            }
        } else {
            view.removed = Some(true);
        }
        return view;
    }
    if f.decision == DecisionKind::Dismissed {
        view.state = CandidateState::Dismissed;
        return view;
    }
    if expired(f.candidate_end, f.now) {
        view.expired = Some(true);
        return view;
    }
    if !f.rule && f.same_count > 0 {
        view.state = CandidateState::Duplicate;
        view.changes_at = earlier(f.same_end, f.candidate_end);
        return view;
    }
    view.changes_at = f.candidate_end;
    if !f.rule {
        view.changes_at = earlier(view.changes_at, f.similar_end);
    }
    if f.auto_save && f.blocked.is_none() {
        view.auto_skipped = f.skipped;
        if f.skipped == Some(SkipReason::Limit) {
            view.changes_at = earlier(view.changes_at, f.next_expiry);
        }
    }
    view
}

pub fn auto_skip(f: &SkipFacts) -> Option<SkipReason> {
    if f.sensitive { return Some(SkipReason::Sensitive); }
    if f.scope == Scope::Project && !f.project_exists { return Some(SkipReason::Scope); }
    if f.chars > f.item_limit || u64::from(f.used) + u64::from(f.chars) > u64::from(f.scope_limit) {
        return Some(SkipReason::Limit);
    }
    None
}
