// LMAP-XK: the auto-approvals that show no tool row (Lair src/logic/approval-rows.ts, commit dc75b4738).
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
pub enum AKind {
    Note,
    Reasoning,
    Plan,
    Command,
    FileChange,
    Tool,
    WebSearch,
    Image,
    Agent,
    Notice,
}

pub struct Act {
    pub id: String,
    pub kind: AKind,
}

#[derive(Clone, Copy)]
pub enum AStatus {
    Pending,
    Accepted,
    Declined,
    Expired,
}

/// `item_id` is empty when the approval has none (Lair only tests it for truthiness).
pub struct Appr {
    pub item_id: String,
    pub auto: bool,
    pub status: AStatus,
}

/// Activity kinds that the progress log draws as a tool row.
pub fn is_tool_kind(kind: AKind) -> bool {
    match kind {
        AKind::Command | AKind::FileChange | AKind::Tool | AKind::WebSearch | AKind::Image | AKind::Agent => true,
        AKind::Note | AKind::Reasoning | AKind::Plan | AKind::Notice => false,
    }
}

fn is_candidate(approvals: &[Appr], at: usize) -> bool {
    match approvals[at].status {
        AStatus::Accepted => approvals[at].auto,
        AStatus::Pending | AStatus::Declined | AStatus::Expired => false,
    }
}

/// The approval shows in a tool row when that row exists and this is the last approval of its item.
fn shown_in_row(tools: &HashSet<&str>, last: &HashMap<&str, usize>, approvals: &[Appr], at: usize) -> bool {
    let id: &str = &approvals[at].item_id;
    if id.is_empty() {
        return false;
    }
    if !tools.contains(id) {
        return false;
    }
    match last.get(id) {
        Some(&k) => k == at,
        None => false,
    }
}

/// Positions of the accepted auto-approvals that no tool row shows, in order.
pub fn unlisted_auto_approvals(activity: &[Act], approvals: &[Appr]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut first: usize = 0;
    while first < approvals.len() && !is_candidate(approvals, first) {
        first += 1;
    }
    // Most requests have no auto-approval: build no tables for them.
    if first == approvals.len() {
        return out;
    }
    let mut tools: HashSet<&str> = HashSet::new();
    let mut i: usize = 0;
    while i < activity.len() {
        if is_tool_kind(activity[i].kind) {
            tools.insert(&activity[i].id);
        }
        i += 1;
    }
    let mut last: HashMap<&str, usize> = HashMap::new();
    let mut j: usize = 0;
    while j < approvals.len() {
        if !approvals[j].item_id.is_empty() {
            last.insert(&approvals[j].item_id, j);
        }
        j += 1;
    }
    let mut k: usize = first;
    while k < approvals.len() {
        if is_candidate(approvals, k) && !shown_in_row(&tools, &last, approvals, k) {
            out.push(k);
        }
        k += 1;
    }
    out
}

/// One flag per approval: does a tool row show it. The tables are built once.
pub fn approvals_shown_in_rows(activity: &[Act], approvals: &[Appr]) -> Vec<bool> {
    let mut tools: HashSet<&str> = HashSet::new();
    let mut i: usize = 0;
    while i < activity.len() {
        if is_tool_kind(activity[i].kind) {
            tools.insert(&activity[i].id);
        }
        i += 1;
    }
    let mut last: HashMap<&str, usize> = HashMap::new();
    let mut j: usize = 0;
    while j < approvals.len() {
        if !approvals[j].item_id.is_empty() {
            last.insert(&approvals[j].item_id, j);
        }
        j += 1;
    }
    let mut out: Vec<bool> = Vec::new();
    let mut k: usize = 0;
    while k < approvals.len() {
        out.push(shown_in_row(&tools, &last, approvals, k));
        k += 1;
    }
    out
}
