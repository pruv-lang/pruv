// LMAP-VA hand Rust: Lair src/backend/file-restore.ts (eaaf5fab3) run / write / settle / late / finish / view / mark / recover decisions.
// Same functions in the same order as root.pruv. The host does every store read and save, the snapshots, the file IO and path math.
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Rewind, Undo, Apply }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group { Restore, Trash, Protect }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action { Write, Trash }
#[derive(Clone, Debug)]
pub struct Item { pub path: String, pub group: Group, pub would_do: Option<Action> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome { Written, Trashed, Skipped, Pending, Unknown }
#[derive(Clone, Debug)]
pub struct FileResult { pub path: String, pub action: Action, pub outcome: Outcome, pub reason: Option<String> }
pub struct Got { pub path: String, pub trashed: bool, pub unknown: bool, pub reason: Option<String> }
pub struct Late { pub results: Vec<FileResult>, pub moved: bool, pub touched: bool, pub confirmed: Vec<String> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Counts { pub wrote: usize, pub trashed: usize, pub skipped: usize, pub unknown: usize }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage { Planned, Writing, Done, Failed, Interrupted }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolve { Keep, Undone, Redone }
pub struct Mark { pub id: String, pub kind: Kind, pub stage: Stage, pub target_turn: Option<String> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlanGate { Refused, Changed, Go }

const MARKS: usize = 20;
const TITLE_UNITS: usize = 500;

// ---------------------------------------------------------------- run (file-restore.ts:749-792)
// requestId reuse: the same session and kind get the stored op's view, anything else is refused
pub fn reuse_ok(existing_session: &str, existing_kind: Kind, session: &str, kind: Kind) -> bool {
    existing_session == session && existing_kind == kind
}

// re-judged plan: not ok -> its reason, another hash -> "changed in the meantime"
pub fn plan_gate(ok: bool, hash: &str, plan_hash: &str) -> PlanGate {
    if !ok {
        return PlanGate::Refused;
    }
    if hash != plan_hash {
        return PlanGate::Changed;
    }
    PlanGate::Go
}

// protect items go only when overwrite holds the path and (not a kept restore, or it has a wouldDo)
pub fn run_work(items: &[Item], kept: bool, overwrite: &[String]) -> Vec<Item> {
    let overwrite: HashSet<&str> = overwrite.iter().map(String::as_str).collect();
    items.iter()
        .filter(|item| item.group != Group::Protect || ((!kept || item.would_do.is_some()) && overwrite.contains(item.path.as_str())))
        .cloned()
        .collect()
}

// ---------------------------------------------------------------- write (file-restore.ts:832-860)
pub fn action_of(item: &Item) -> Action {
    if item.group == Group::Trash || item.would_do == Some(Action::Trash) { Action::Trash } else { Action::Write }
}

// the batch rows saved as pending before any of them is written
pub fn pending_rows(batch: &[Item]) -> Vec<FileResult> {
    batch.iter().map(|item| FileResult { path: item.path.clone(), action: action_of(item), outcome: Outcome::Pending, reason: None }).collect()
}

// `!rel || rel.split('/')[0] === '..' || isAbsolute(rel)` (POSIX isAbsolute)
pub fn rel_outside(rel: &str) -> bool {
    let b = rel.as_bytes();
    b.is_empty() || b[0] == b'/' || b == b".." || b.starts_with(b"../")
}

pub fn outside_skip(path: &str, action: Action) -> FileResult {
    FileResult { path: path.to_string(), action, outcome: Outcome::Skipped, reason: Some("작업 폴더 밖 경로라 휴지통으로 옮기지 못했어.".to_string()) }
}

// ---------------------------------------------------------------- settle / late (file-restore.ts:933-1004)
// `got.reason ? `${base} ${reason}` : base`
fn with_reason(base: &str, reason: &Option<String>) -> String {
    match reason {
        Some(r) if !r.is_empty() => {
            let mut s = String::with_capacity(base.len() + 1 + r.len());
            s.push_str(base);
            s.push(' ');
            s.push_str(r);
            s
        }
        _ => base.to_string(),
    }
}

fn row(item: &FileResult, outcome: Outcome, reason: Option<String>) -> FileResult {
    FileResult { path: item.path.clone(), action: item.action, outcome, reason }
}

// each pending result (looked up by the host-computed rel) becomes trashed / unknown / skipped / unknown-by-silence
pub fn settle(results: &[FileResult], rels: &[String], got: &[Got], changed: &[String], timed_out: bool) -> Vec<FileResult> {
    // `new Map(results.map(item => [item.path, item]))`: the last report of a path wins
    let found: HashMap<&str, usize> = got.iter().enumerate().map(|(i, g)| (g.path.as_str(), i)).collect();
    let changed: HashSet<&str> = changed.iter().map(String::as_str).collect();
    let mut out = Vec::with_capacity(results.len());
    for (item, rel) in results.iter().zip(rels) {
        if item.outcome != Outcome::Pending {
            out.push(item.clone());
            continue;
        }
        let next = match found.get(rel.as_str()) {
            Some(&k) if got[k].trashed => row(item, Outcome::Trashed, None),
            Some(&k) if got[k].unknown => row(item, Outcome::Unknown, Some(with_reason("휴지통 이동 결과를 받지 못해 옮겼는지 알 수 없어.", &got[k].reason))),
            Some(&k) => {
                let reason = if changed.contains(rel.as_str()) { "그사이 바뀌어 옮기지 않았어.".to_string() } else { with_reason("휴지통으로 옮기지 못했어.", &got[k].reason) };
                row(item, Outcome::Skipped, Some(reason))
            }
            None if timed_out => row(item, Outcome::Unknown, Some("화면이 휴지통 결과를 알리지 않아 옮겼는지 알 수 없어.".to_string())),
            None => row(item, Outcome::Unknown, Some("휴지통 결과에 이 파일이 없어 옮겼는지 알 수 없어.".to_string())),
        };
        out.push(next);
    }
    out
}

// a late report settles unknown results only; an unknown or missing report leaves the result as it is
pub fn late(results: &[FileResult], rels: &[String], got: &[Got]) -> Late {
    // `new Map(results.map(item => [item.path, item]))`: the last report of a path wins
    let found: HashMap<&str, usize> = got.iter().enumerate().map(|(i, g)| (g.path.as_str(), i)).collect();
    let mut out = Vec::with_capacity(results.len());
    let mut confirmed = Vec::new();
    let (mut moved, mut touched) = (false, false);
    for (item, rel) in results.iter().zip(rels) {
        let report = if item.outcome == Outcome::Unknown { found.get(rel.as_str()).map(|&k| &got[k]) } else { None };
        match report {
            Some(g) if !g.unknown => {
                touched = true;
                if g.trashed {
                    moved = true;
                    confirmed.push(item.path.clone());
                    out.push(row(item, Outcome::Trashed, None));
                } else {
                    out.push(row(item, Outcome::Skipped, Some(with_reason("휴지통으로 옮기지 못했어.", &g.reason))));
                }
            }
            _ => out.push(item.clone()),
        }
    }
    Late { results: out, moved, touched, confirmed }
}

// `[...new Set([...old, ...paths])]` with paths = the confirmed paths the host saw deleted in the late snapshot and gone from disk
pub fn late_paths(old: &[String], confirmed: &[String], deleted: &[bool]) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::with_capacity(old.len() + confirmed.len());
    let mut out = Vec::with_capacity(old.len() + confirmed.len());
    for p in old {
        if seen.insert(p) {
            out.push(p.clone());
        }
    }
    for (p, &gone) in confirmed.iter().zip(deleted) {
        if gone && seen.insert(p) {
            out.push(p.clone());
        }
    }
    out
}

// ---------------------------------------------------------------- view / finish (file-restore.ts:1020-1034)
pub fn view_counts(results: &[FileResult]) -> Counts {
    let mut c = Counts { wrote: 0, trashed: 0, skipped: 0, unknown: 0 };
    for r in results {
        match r.outcome {
            Outcome::Written => c.wrote += 1,
            Outcome::Trashed => c.trashed += 1,
            Outcome::Skipped => c.skipped += 1,
            Outcome::Unknown => c.unknown += 1,
            Outcome::Pending => {}
        }
    }
    c
}

// a done op closes the row it undid (undone) and an interrupted rewind of the same target (redone, wins over undone)
pub fn resolve_marks(marks: &[Mark], stage: Stage, undo_of: &Option<String>, kind: Kind, target_turn: &Option<String>, op_id: &str) -> Vec<Resolve> {
    let undo_of = undo_of.as_deref().filter(|u| !u.is_empty());
    marks.iter().map(|m| {
        if stage != Stage::Done {
            return Resolve::Keep;
        }
        if kind == Kind::Rewind && m.kind == Kind::Rewind && m.stage == Stage::Interrupted && m.target_turn == *target_turn && m.id != op_id {
            return Resolve::Redone;
        }
        if undo_of == Some(m.id.as_str()) { Resolve::Undone } else { Resolve::Keep }
    }).collect()
}

// ---------------------------------------------------------------- mark / recover (file-restore.ts:1045-1094)
pub fn find_mark(marks: &[Mark], op_id: &str) -> Option<usize> {
    marks.iter().position(|m| m.id == op_id)
}

// an apply row goes right after the branch answer (else the last turn), any other row after the last turn
pub fn after_turn(turn_ids: &[String], branch_turn: &Option<String>) -> Option<usize> {
    if let Some(b) = branch_turn {
        if let Some(i) = turn_ids.iter().position(|t| t == b) {
            return Some(i);
        }
    }
    turn_ids.len().checked_sub(1)
}

// `title.slice(0, 500)` in UTF-16 units (KD-8: an astral char that would straddle the cut is dropped)
pub fn mark_title(title: &str) -> &str {
    if title.len() <= TITLE_UNITS {
        return title;
    }
    let mut units = 0;
    for (i, c) in title.char_indices() {
        units += c.len_utf16();
        if units > TITLE_UNITS {
            return &title[..i];
        }
    }
    title
}

// `list.slice(-MARKS)`
pub fn keep_marks(mut marks: Vec<Mark>) -> Vec<Mark> {
    if marks.len() > MARKS {
        let drop = marks.len() - MARKS;
        marks.drain(..drop);
    }
    marks
}

// app start: planned -> failed, writing -> interrupted
pub fn recover_stage(stage: Stage) -> Stage {
    match stage {
        Stage::Planned => Stage::Failed,
        Stage::Writing => Stage::Interrupted,
        other => other,
    }
}
