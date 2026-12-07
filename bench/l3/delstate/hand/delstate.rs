// LMAP-TS hand Rust: Lair 6abd85a4d src/backend/delegation-write.ts write-attempt state decisions (workerDirectory, applyProblem,
// writeWaitingPick, writeApplyWaiting, liveAttempts, aggregateStatus, settleAttempt picks, settleWriteRecord picks, cutPaths,
// placeSweepSets, applicableCandidate, attemptLive). The host keeps the records, `new Date()`, texts, `delete` of fields and
// the path joins (`join`, `placeDir`). Text clips count UTF-16 units from the UTF-8 bytes once: the walk is over `u8` / `usize`.
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq)]
pub enum AStatus { Preparing, Running, Completed, Failed, Timeout, Stopped, Interrupted, Unknown }
#[derive(Clone, Copy, PartialEq)]
pub enum DStatus { Running, Completed, Failed, Timeout, Stopped, Interrupted, Unknown }
#[derive(Clone, Copy, PartialEq)]
pub enum Outcome { Applied, Discarded }
#[derive(Clone, Copy, PartialEq)]
pub enum Refusal { AlreadyApplied, AlreadyDiscarded, RunningApply, ReapFailed, Blocked, OpsFull, NoFileList, NoChangedFiles }
#[derive(Clone, Copy, PartialEq)]
pub enum ApplyMode { Auto, Pick, Off }

// one attempt: the fields the decisions read (`files` is the changed-file count, None = no list)
pub struct Att { pub status: AStatus, pub blocked: bool, pub reap_failed: bool, pub files_error: bool, pub has_place: bool, pub has_error: bool, pub files: Option<usize> }

const WRITE_OPS_MAX: usize = 40;
const LIST_MAX: usize = 40;
const ERROR_UNITS: usize = 4000;

// `workerDirectory` (79-81): the part list of scopeRel / startRel on '/', empties dropped, joined with '/'; the host joins it to the copy dir.
pub fn worker_tail(scope_rel: &str, start_rel: &str) -> String {
    let mut out = String::new();
    for rel in [scope_rel, start_rel] {
        for part in rel.split('/') {
            if part.is_empty() { continue; }
            if !out.is_empty() { out.push('/'); }
            out.push_str(part);
        }
    }
    out
}

// `attemptLive` (906), copied from bench/l3/delrestore
pub fn attempt_live(status: AStatus) -> bool { status == AStatus::Preparing || status == AStatus::Running }

// `applicableCandidate` (911-913)
fn applicable(a: &Att) -> bool {
    a.status == AStatus::Completed && !a.blocked && !a.reap_failed && !a.files_error && matches!(a.files, Some(n) if n > 0)
}

// `applyProblem` (916-926) for the attempt at `pick`
pub fn apply_problem(item_running: bool, outcome: Option<Outcome>, ops: usize, attempts: &[Att], pick: usize) -> Option<Refusal> {
    if let Some(o) = outcome { return Some(if o == Outcome::Applied { Refusal::AlreadyApplied } else { Refusal::AlreadyDiscarded }); }
    if item_running || attempts.iter().any(|a| attempt_live(a.status)) { return Some(Refusal::RunningApply); }
    let a = &attempts[pick];
    if a.reap_failed { return Some(Refusal::ReapFailed); }
    if a.blocked { return Some(Refusal::Blocked); }
    if ops >= WRITE_OPS_MAX { return Some(Refusal::OpsFull); }
    match a.files {
        None => return Some(Refusal::NoFileList),
        Some(_) if a.files_error => return Some(Refusal::NoFileList),
        Some(0) => return Some(Refusal::NoChangedFiles),
        Some(_) => {}
    }
    None
}

// `writeWaitingPick` (928-930)
pub fn write_waiting_pick(write_mode: bool, has_write: bool, outcome: Option<Outcome>, scheduled: bool, attempts: &[Att]) -> bool {
    write_mode && has_write && outcome.is_none() && !scheduled && attempts.iter().any(|a| matches!(a.files, Some(n) if n > 0))
}

// `writeApplyWaiting` (935-939)
pub fn write_apply_waiting(write_mode: bool, has_write: bool, item_running: bool, outcome: Option<Outcome>, scheduled: bool, attempts: &[Att]) -> usize {
    if !write_mode || !has_write || item_running || outcome.is_some() || scheduled { return 0; }
    attempts.iter().filter(|a| a.has_place && applicable(a)).count()
}

// `liveAttempts` (941)
pub fn live_attempts(attempts: &[Att]) -> usize { attempts.iter().filter(|a| attempt_live(a.status)).count() }

fn dstatus(s: AStatus) -> DStatus {
    match s {
        AStatus::Preparing | AStatus::Running => DStatus::Running,
        AStatus::Completed => DStatus::Completed,
        AStatus::Failed => DStatus::Failed,
        AStatus::Timeout => DStatus::Timeout,
        AStatus::Stopped => DStatus::Stopped,
        AStatus::Interrupted => DStatus::Interrupted,
        AStatus::Unknown => DStatus::Unknown,
    }
}

// `aggregateStatus` (944-952)
pub fn aggregate_status(attempts: &[Att], map_interrupted: bool) -> DStatus {
    let mut seen = [false; 7];
    for a in attempts { seen[dstatus(a.status) as usize] = true; }
    if seen[DStatus::Completed as usize] { return DStatus::Completed; }
    let distinct = seen.iter().filter(|s| **s).count();
    let status = if distinct == 1 { dstatus(attempts[0].status) }
        else if seen[DStatus::Failed as usize] { DStatus::Failed }
        else if seen[DStatus::Timeout as usize] { DStatus::Timeout }
        else if seen[DStatus::Stopped as usize] { DStatus::Stopped }
        else { DStatus::Interrupted };
    if status == DStatus::Interrupted && map_interrupted { DStatus::Failed } else { status }
}

// the byte end of the first `units` UTF-16 units of `text` (a pair that would be split is dropped whole) and whether the text is longer
pub struct UnitCut { pub end: usize, pub over: bool }
pub fn clip_text(text: &str, units: usize) -> UnitCut {
    let bytes = text.as_bytes();
    let (mut i, mut used) = (0usize, 0usize);
    while i < bytes.len() {
        let c = bytes[i];
        let (width, w) = if c >= 240 { (4, 2) } else if c >= 224 { (3, 1) } else if c >= 192 { (2, 1) } else { (1, 1) };
        if used + w > units { return UnitCut { end: i, over: true }; }
        used += w;
        i += width;
    }
    UnitCut { end: bytes.len(), over: false }
}

// `settleAttempt` (958-980): what the pick reads of `got`
pub struct Got { pub unconfirmed: bool, pub error: Option<String>, pub files: Option<usize>, pub blocked: bool, pub ignored_new: bool }
pub struct Settled { pub clear_pid: bool, pub result_unknown: bool, pub error: Option<String>, pub keep_ignored: bool, pub remove_place: bool }
pub fn settle_attempt(got: &Got, reap_failed: bool, has_place: bool) -> Settled {
    let error = match &got.error {
        Some(e) if !e.is_empty() => Some(e[..clip_text(e, ERROR_UNITS).end].to_string()),
        _ => None,
    };
    let empty = has_place && got.files == Some(0) && !got.blocked;
    Settled { clear_pid: !got.unconfirmed && !reap_failed, result_unknown: got.unconfirmed, error,
        keep_ignored: empty && got.ignored_new, remove_place: empty && !got.ignored_new }
}

// `settleWriteRecord` (986-1004) picks
pub struct AutoPick { pub auto: Option<usize>, pub candidates: usize, pub mode: ApplyMode, pub first_error: Option<usize> }
pub fn settle_pick(attempts: &[Att], policy_on: bool, recovered: bool) -> AutoPick {
    let mut candidates = 0;
    let mut only = None;
    let mut first_error = None;
    for (i, a) in attempts.iter().enumerate() {
        if applicable(a) { candidates += 1; if only.is_none() { only = Some(i); } }
        if first_error.is_none() && a.has_error { first_error = Some(i); }
    }
    let auto = if policy_on && !recovered && candidates == 1 { only } else { None };
    let mode = if auto.is_some() { ApplyMode::Auto } else if policy_on && candidates > 1 { ApplyMode::Pick } else { ApplyMode::Off };
    AutoPick { auto, candidates, mode, first_error }
}

// `cutPaths` (1007-1008): the host formats `… 외 N개`
pub struct Cut { pub kept: usize, pub rest: usize }
pub fn cut_paths(n: usize) -> Cut { if n > LIST_MAX { Cut { kept: LIST_MAX, rest: n - LIST_MAX } } else { Cut { kept: n, rest: 0 } } }

// `placeSweepSets` (1042-1063): `placed` is the host-joined `placeDir(dataDir, id, attemptId)`; only write delegations are passed
pub struct AttP { pub placed: String, pub status: AStatus, pub place_dir: Option<String>, pub place_removed: bool, pub worker_started: bool, pub start_cp: bool }
pub struct DelegW { pub id: String, pub root: String, pub attempts: Vec<AttP> }
pub struct Sweep { pub live: Vec<String>, pub roots: Vec<String>, pub known: Vec<String>, pub released: Vec<String> }

struct Ordered<'a> { seen: HashSet<&'a str>, order: Vec<String> }
impl<'a> Ordered<'a> {
    fn new() -> Self { Ordered { seen: HashSet::new(), order: Vec::new() } }
    fn add(&mut self, s: &'a str) { if self.seen.insert(s) { self.order.push(s.to_string()); } }
}

pub fn sweep_sets(delegs: &[DelegW], dropped: &[String]) -> Sweep {
    let (mut live, mut roots, mut known, mut released) = (Ordered::new(), Ordered::new(), Ordered::new(), Ordered::new());
    for d in dropped { known.add(d); }
    for item in delegs {
        known.add(&item.id);
        roots.add(&item.root);
        for a in &item.attempts {
            if let Some(dir) = &a.place_dir {
                if !attempt_live(a.status) && !a.worker_started && !a.start_cp {
                    released.add(dir);
                    released.add(&a.placed);
                } else { live.add(dir); }
            } else if a.place_removed { released.add(&a.placed); }
        }
    }
    Sweep { live: live.order, roots: roots.order, known: known.order, released: released.order }
}
