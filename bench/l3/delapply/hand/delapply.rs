// LMAP-TR hand Rust: Lair 6abd85a4d src/backend/delegation-write.ts apply / undo planning (decision half). The host keeps
// the file and vault reads, sha256, the git merge, reason texts and every write; it passes kinds plus sha digests
// (equal digest = equal bytes; a link target is passed as the digest of its text). Bytes are never walked here.
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub enum Act { Write, Delete }
#[derive(Clone, Copy, PartialEq)]
pub enum FKind { Added, Modified, Deleted, Unknown }
#[derive(Clone, Copy, PartialEq)]
pub enum SnapKind { File, Exec, Link }
#[derive(Clone, PartialEq)]
pub struct SnapRef { pub kind: SnapKind, pub sha: String }
#[derive(Clone, Copy, PartialEq)]
pub enum CurKind { NoFile, File, Exec, Link, Other }
pub struct FileIn { pub kind: FKind, pub safe: bool, pub snap_err: bool, pub cur: CurKind, pub cur_sha: String, pub base: Option<SnapRef>, pub cand: Option<SnapRef> }
#[derive(Clone, Copy, PartialEq)]
pub enum JState { Apply, Same, Conflict }
#[derive(Clone, Copy, PartialEq)]
pub enum Reason { Same, Unsafe, SnapshotUnreadable, CurrentOther, ChangedSince }
pub struct Judged { pub at: usize, pub action: Act, pub state: JState, pub reason: Option<Reason> }

// `matches` (511-517): the current state against a snapshot file (None = absent).
fn matches(cur: CurKind, cur_sha: &str, wanted: Option<&SnapRef>, windows: bool) -> bool {
    let Some(w) = wanted else { return cur == CurKind::NoFile };
    if w.kind == SnapKind::Link { return cur == CurKind::Link && cur_sha == w.sha; }
    if cur != CurKind::File && cur != CurKind::Exec { return false; }
    let mode = windows || (cur == CurKind::Exec) == (w.kind == SnapKind::Exec);
    mode && cur_sha == w.sha
}

// `hasSha` (520-524): a regular file whose sha256 equals `hex` (and, off Windows, whose kind equals `kind`).
fn has_sha(cur: CurKind, cur_sha: &str, hex: Option<&str>, kind: Option<WKind>, windows: bool) -> bool {
    let Some(hex) = hex else { return false };
    if cur != CurKind::File && cur != CurKind::Exec { return false; }
    if let Some(k) = kind {
        if !windows && (cur == CurKind::Exec) != (k == WKind::Exec) { return false; }
    }
    cur_sha == hex
}

// `judgeAttempt` (550-576) decision part.
pub fn judge_items(files: &[FileIn], windows: bool) -> Vec<Judged> {
    let mut out = Vec::new();
    for (at, f) in files.iter().enumerate() {
        if f.kind == FKind::Unknown { continue; }
        let action = if f.kind == FKind::Deleted { Act::Delete } else { Act::Write };
        if !f.safe { out.push(Judged { at, action, state: JState::Conflict, reason: Some(Reason::Unsafe) }); continue; }
        if f.snap_err { out.push(Judged { at, action, state: JState::Conflict, reason: Some(Reason::SnapshotUnreadable) }); continue; }
        let (state, reason) = if matches(f.cur, &f.cur_sha, f.cand.as_ref(), windows) { (JState::Same, Some(Reason::Same)) }
            else if matches(f.cur, &f.cur_sha, f.base.as_ref(), windows) { (JState::Apply, None) }
            else if f.cur == CurKind::Other { (JState::Conflict, Some(Reason::CurrentOther)) }
            else { (JState::Conflict, Some(Reason::ChangedSince)) };
        out.push(Judged { at, action, state, reason });
    }
    out
}

pub struct Item { pub action: Act, pub state: JState, pub merged: bool }
pub struct Preview { pub write: usize, pub remove: usize, pub same: usize, pub conflicts: usize }

// `previewOf` (578-582) counts.
pub fn preview_counts(items: &[Item]) -> Preview {
    let mut p = Preview { write: 0, remove: 0, same: 0, conflicts: 0 };
    for it in items {
        match it.state {
            JState::Apply => { if it.action == Act::Write { p.write += 1; } else { p.remove += 1; } }
            JState::Same => p.same += 1,
            JState::Conflict => p.conflicts += 1,
        }
    }
    p
}

#[derive(Clone, Copy, PartialEq)]
pub enum PlanAct { MergedWrite, Apply, SkipSame, SkipConflict }
pub struct PlanRow { pub act: PlanAct }

// `applyPlan` (734-753): `merged` is "the host's merge map holds this path" (only read for a conflicting write).
pub fn apply_plan(items: &[Item]) -> Vec<PlanRow> {
    let mut rows = Vec::with_capacity(items.len());
    for it in items {
        let act = if it.state == JState::Conflict && it.action == Act::Write && it.merged { PlanAct::MergedWrite }
            else if it.state == JState::Apply { PlanAct::Apply }
            else if it.state == JState::Same { PlanAct::SkipSame }
            else { PlanAct::SkipConflict };
        rows.push(PlanRow { act });
    }
    rows
}

#[derive(Clone, Copy, PartialEq)]
pub enum OpResult { Pending, Written, Deleted, Skipped, Failed }
#[derive(Clone, Copy, PartialEq)]
pub enum WKind { File, Exec }
pub struct OpFile { pub path: String, pub result: OpResult, pub merged: bool, pub written_sha: Option<String>, pub written_kind: Option<WKind> }
pub struct Op { pub has_before: bool, pub has_after: bool, pub files: Vec<OpFile> }
#[derive(Clone, Copy, PartialEq)]
pub enum UndoAct { FailMergedUnknown, SkipResultMissing, Restore }
// One row per distinct written / deleted path in first-seen order: the first op that wrote it gives the "before"
// (None = the base snapshot), the last op / file give result, candidate and written sha / kind.
pub struct Bound { pub last_op: usize, pub file: usize, pub before_op: Option<usize>, pub act: UndoAct }

// `pathBounds` (761-771) + the step pick of `undoPlan` (777-799) up to the vault read.
pub fn undo_bounds(ops: &[Op]) -> Vec<Bound> {
    let mut slot: HashMap<&str, usize> = HashMap::new();
    let mut out: Vec<Bound> = Vec::new();
    for (oi, op) in ops.iter().enumerate() {
        for (fi, f) in op.files.iter().enumerate() {
            if f.result != OpResult::Written && f.result != OpResult::Deleted { continue; }
            let merged = f.result == OpResult::Written && f.merged;
            let has_after = f.result != OpResult::Deleted && !merged && op.has_after;
            let act = if merged && f.written_sha.is_none() { UndoAct::FailMergedUnknown }
                else if f.result == OpResult::Written && !merged && !has_after { UndoAct::SkipResultMissing }
                else { UndoAct::Restore };
            match slot.get(f.path.as_str()) {
                Some(&s) => { out[s].last_op = oi; out[s].file = fi; out[s].act = act; }
                None => {
                    slot.insert(f.path.as_str(), out.len());
                    out.push(Bound { last_op: oi, file: fi, before_op: if op.has_before { Some(oi) } else { None }, act });
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ans { Existed, Absent, Failed }
pub struct UndoIn { pub act: UndoAct, pub before: Ans, pub written: bool, pub merged: bool }
#[derive(Clone, Copy, PartialEq)]
pub enum From { NoFrom, Id, Sha }
#[derive(Clone, Copy, PartialEq)]
pub enum URsn { MergedUnknown, ResultMissing, BeforeReadFailed }
pub struct UndoOut { pub result: OpResult, pub action: Act, pub reason: Option<URsn>, pub from: From, pub restore: bool }

// the rest of `undoPlan`: `before` is the answer of `vault.readFile(beforeId, path)`.
pub fn undo_rows(rows: &[UndoIn]) -> Vec<UndoOut> {
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let row = if r.act == UndoAct::FailMergedUnknown {
            UndoOut { result: OpResult::Failed, action: Act::Write, reason: Some(URsn::MergedUnknown), from: From::NoFrom, restore: false }
        } else if r.act == UndoAct::SkipResultMissing {
            UndoOut { result: OpResult::Skipped, action: Act::Write, reason: Some(URsn::ResultMissing), from: From::NoFrom, restore: false }
        } else if r.before == Ans::Failed {
            UndoOut { result: OpResult::Failed, action: Act::Write, reason: Some(URsn::BeforeReadFailed), from: From::NoFrom, restore: false }
        } else {
            let existed = r.before == Ans::Existed;
            let from = if !r.written { From::NoFrom } else if r.merged { From::Sha } else { From::Id };
            UndoOut { result: OpResult::Pending, action: if existed { Act::Write } else { Act::Delete }, reason: None, from, restore: existed }
        };
        out.push(row);
    }
    out
}

// `undoable` (802) is `undoSources(write).length > 0`: undoSources is bench/l3/ckptkeep (not re-ported).

#[derive(Clone, Copy, PartialEq)]
pub enum OpKind { Apply, Undo }
#[derive(Clone, Copy, PartialEq)]
pub enum RecReason { NotWritten, UnsafePath, Confirmed, Differs, BeforeMissing, ResultMissing, ApplyMissing, InspectFailed }
pub struct PendFile {
    pub safe: bool, pub action: Act, pub merged: bool,
    pub has_before: bool, pub has_after: bool, pub bound_present: bool,
    pub w_sha: Option<String>, pub w_kind: Option<WKind>,
    pub read_err: bool, pub cur: CurKind, pub cur_sha: String,
    pub intended: Option<SnapRef>, pub original: Option<SnapRef>, pub before: Option<SnapRef>,
}
pub struct RecRow { pub result: OpResult, pub reason: RecReason }

// `reconcileInterrupted` (809-859): the verdict of each pending file.
pub fn reconcile(kind: OpKind, was_writing: bool, files: &[PendFile], windows: bool) -> Vec<RecRow> {
    let mut out = Vec::with_capacity(files.len());
    for f in files {
        let (result, reason) = reconcile_one(kind, was_writing, f, windows);
        out.push(RecRow { result, reason });
    }
    out
}

fn reconcile_one(kind: OpKind, was_writing: bool, f: &PendFile, windows: bool) -> (OpResult, RecReason) {
    if !was_writing { return (OpResult::Skipped, RecReason::NotWritten); }
    if !f.safe { return (OpResult::Failed, RecReason::UnsafePath); }
    let cur = f.cur_sha.as_str();
    if kind == OpKind::Apply && f.merged {
        if !f.has_before { return (OpResult::Failed, RecReason::BeforeMissing); }
        if has_sha(f.cur, cur, f.w_sha.as_deref(), f.w_kind, windows) { return (OpResult::Written, RecReason::Confirmed); }
        if f.read_err { return (OpResult::Failed, RecReason::InspectFailed); }
        if matches(f.cur, cur, f.before.as_ref(), windows) { return (OpResult::Skipped, RecReason::NotWritten); }
        return (OpResult::Failed, RecReason::Differs);
    }
    if kind == OpKind::Apply {
        if f.action == Act::Write && !f.has_after { return (OpResult::Failed, RecReason::ResultMissing); }
        if !f.has_before { return (OpResult::Failed, RecReason::BeforeMissing); }
    } else if !f.bound_present {
        return (OpResult::Failed, RecReason::ApplyMissing);
    }
    if f.read_err { return (OpResult::Failed, RecReason::InspectFailed); }
    if matches(f.cur, cur, f.intended.as_ref(), windows) {
        return (if f.action == Act::Delete { OpResult::Deleted } else { OpResult::Written }, RecReason::Confirmed);
    }
    let original = if kind == OpKind::Undo && f.merged && f.w_sha.is_some() { has_sha(f.cur, cur, f.w_sha.as_deref(), f.w_kind, windows) }
        else { matches(f.cur, cur, f.original.as_ref(), windows) };
    if original { (OpResult::Skipped, RecReason::NotWritten) } else { (OpResult::Failed, RecReason::Differs) }
}

pub struct FileCh { pub added: i64, pub removed: i64, pub has_added: bool, pub has_removed: bool }
pub struct Totals { pub added: i64, pub removed: i64 }

// `lineTotals` (479-484); the JS double sum is an i64 wrapping sum here (KD-1).
pub fn line_totals(files: &[FileCh]) -> Totals {
    let mut t = Totals { added: 0, removed: 0 };
    for f in files {
        if f.has_added { t.added = t.added.wrapping_add(f.added); }
        if f.has_removed { t.removed = t.removed.wrapping_add(f.removed); }
    }
    t
}
