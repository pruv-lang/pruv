// LMAP-TZ hand Rust: the decision half of Lair 5144fa1c7 src/backend/project-relocate/commit.ts (inside records, the
// worktree path map, settings / archive conflicts, repair groups, the session id union, rule-target remap, the failure and
// recovery tables). The host keeps every fs call, readJob / writeJob / removeJob, deps.*, vault.*, repairWorktrees,
// relocateRows, projectName, the WireError texts, the memory switch, Date.now and the running flag; it runs the fs steps
// between the table calls, in Lair's order (README.md "Entries"). is_sep .. within_path / map_path are bench/l3/relocrows'
// functions and `within` is bench/l3/relocblock's, copied unchanged with the helpers they call; `is_blank` / `byte` are
// bench/l3/relocblock's. Bytes are walked as u8 with usize positions, never widened to i64 (LMAPHE-S1).
#![allow(dead_code)]
use std::collections::HashSet;

// ------------------------------------------------------------------ shared separator rule (later file pieces reuse it)
/// Path separator of one OS: '/' everywhere, '\' too on Windows.
pub fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}

/// End of the segment that starts at `i`: the next separator or the end.
pub fn seg_end(p: &[u8], windows: bool, i: usize) -> usize {
    let mut j = i;
    while j < p.len() && !is_sep(windows, p[j]) {
        j += 1;
    }
    j
}

fn is_dotdot(p: &[u8], a: usize, b: usize) -> bool {
    b - a == 2 && p[a] == b'.' && p[a + 1] == b'.'
}

/// normalizeString: the kept segments of `p` as [lo, hi) spans. '.' and empty segments drop; '..' pops the last kept
/// segment unless there is none or it is '..' itself, and then stays only when `above_root`.
fn norm_spans(p: &[u8], above_root: bool, lo: &mut Vec<usize>, hi: &mut Vec<usize>) {
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, false, i);
        if is_dotdot(p, i, e) {
            let k = lo.len();
            if k > 0 && !is_dotdot(p, lo[k - 1], hi[k - 1]) {
                lo.truncate(k - 1);
                hi.truncate(k - 1);
            } else if above_root {
                lo.push(i);
                hi.push(e);
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            lo.push(i);
            hi.push(e);
        }
        i = e + 1;
    }
}

fn push_spans(mut out: String, p: &str, lo: &[usize], hi: &[usize]) -> String {
    let mut k = 0;
    while k < lo.len() {
        if k > 0 {
            out.push('/');
        }
        out.push_str(&p[lo[k]..hi[k]]);
        k += 1;
    }
    out
}

/// posix.resolve of an absolute path: '/' and the normalized segments, no trailing '/'.
pub fn resolve_abs(p: &str) -> String {
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    norm_spans(p.as_bytes(), false, &mut lo, &mut hi);
    let out = String::from("/");
    push_spans(out, p, &lo, &hi)
}

/// posix.normalize.
pub fn normalize(p: &str) -> String {
    let b = p.as_bytes();
    if b.is_empty() {
        return String::from(".");
    }
    let abs = b[0] == b'/';
    let trailing = b[b.len() - 1] == b'/';
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    norm_spans(b, !abs, &mut lo, &mut hi);
    if lo.is_empty() {
        if abs {
            return String::from("/");
        }
        return String::from(if trailing { "./" } else { "." });
    }
    let out = if abs { String::from("/") } else { String::new() };
    let mut out = push_spans(out, p, &lo, &hi);
    if trailing {
        out.push('/');
    }
    out
}

/// posix.join(to, part) for a non-empty `part`.
pub fn join(to: &str, part: &str) -> String {
    if to.is_empty() {
        return normalize(part);
    }
    let mut joined = String::from(to);
    joined.push('/');
    joined.push_str(part);
    normalize(&joined)
}

// ------------------------------------------------------------------ project-relocate/map.ts createPathMap (posix)
/// Where `path` moves when the project folder `from` moves to `to`; a path outside `from` stays as it is.
/// A `from` that is not absolute would resolve against process.cwd(); the port keeps the path (KD-1).
pub fn map_path(from: &str, to: &str, path: &str) -> String {
    let p = path.as_bytes();
    let f = from.as_bytes();
    if p.is_empty() || p[0] != b'/' || f.is_empty() || f[0] != b'/' {
        return String::from(path);
    }
    let rf = resolve_abs(from);
    let rp = resolve_abs(path);
    let (a, b) = (rf.as_bytes(), rp.as_bytes());
    if a == b {
        return String::from(to);
    }
    // withinKey: rp starts with rf + '/' (rf itself when it is the root).
    let start = if a.len() == 1 { 1 } else { a.len() + 1 };
    if b.len() < start || (a.len() > 1 && (&b[..a.len()] != a || b[a.len()] != b'/')) {
        return String::from(path);
    }
    // escapes(): a part starting "..\" counts as leaving the folder on posix too (accident kept, KD-2).
    if b.len() >= start + 3 && b[start] == b'.' && b[start + 1] == b'.' && b[start + 2] == b'\\' {
        return String::from(path);
    }
    join(to, &rp[start..])
}


// ------------------------------------------------------------------ path-compare.ts withinPath (posix, allowSame)
/// withinKey(rootKey, pathKey, true, posix) (bench/l3/pathcmp within_key, the posix arm).
fn within_key(r: &[u8], p: &[u8]) -> bool {
    if r == p {
        return true;
    }
    if !r.is_empty() && r[r.len() - 1] == b'/' {
        return p.starts_with(r);
    }
    p.len() > r.len() && p.starts_with(r) && p[r.len()] == b'/'
}

/// withinPath(from, key) on posix. A relative or empty side would resolve against process.cwd(); the port says
/// "not inside" (KD-1, the same rule as map_path's KD-1).
fn within_path(from: &str, key: &str) -> bool {
    let (f, k) = (from.as_bytes(), key.as_bytes());
    if f.is_empty() || f[0] != b'/' || k.is_empty() || k[0] != b'/' {
        return false;
    }
    within_key(resolve_abs(from).as_bytes(), resolve_abs(key).as_bytes())
}

// ------------------------------------------------------------------ scope.ts (back part)
const MAX_TEXT: usize = 1_000_000;

fn within(from: &str, key: &str) -> bool {
    from.len() <= MAX_TEXT && key.len() <= MAX_TEXT && within_path(from, key)
}

// ------------------------------------------------------------------ commit.ts
/// A path over 1 MB counts as outside / stays as it is (map_path's bound, relocrows README G1; README KD-4).
fn mapped(from: &str, to: &str, path: &str) -> String {
    if from.len() > MAX_TEXT || to.len() > MAX_TEXT || path.len() > MAX_TEXT {
        return String::from(path);
    }
    map_path(from, to, path)
}

fn mapped_opt(from: &str, to: &str, path: &Option<String>) -> Option<String> {
    match path {
        Some(p) => Some(mapped(from, to, p)),
        None => None,
    }
}

fn within_opt(from: &str, path: &Option<String>) -> bool {
    match path {
        Some(p) => within(from, p),
        None => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WtKind { Worktree, Copy }

/// One worktree record with the fields commit reads; `removed` is `stage === 'removed'` (liveWorktree, bench/l3/relocscope).
pub struct WtRec {
    pub source_root: String,
    pub dir: String,
    pub prep_root: Option<String>,
    pub managed_dir: Option<String>,
    pub removed: bool,
    pub kind: WtKind,
    pub session_ids: Vec<String>,
    pub manifest_file: Option<String>,
    pub backup_dir: Option<String>,
    pub log_file: Option<String>,
}

pub struct WtMapped {
    pub source_root: String,
    pub dir: String,
    pub prep_root: Option<String>,
    pub managed_dir: Option<String>,
    pub manifest_file: Option<String>,
    pub backup_dir: Option<String>,
    pub log_file: Option<String>,
}

fn live(record: &WtRec) -> bool {
    !record.removed
}

fn inside(from: &str, record: &WtRec) -> bool {
    within(from, &record.source_root) || within(from, &record.dir) || within_opt(from, &record.prep_root) || within_opt(from, &record.managed_dir)
}

pub struct Inside { pub records: Vec<usize>, pub hold: Vec<String> }

/// `deps.worktreeRecords().filter(inside)` and the hold list: from, to, then the dirs of the live inside records.
pub fn inside_records(from: &str, to: &str, records: &[WtRec]) -> Inside {
    let mut picked: Vec<usize> = Vec::new();
    let mut hold: Vec<String> = Vec::new();
    hold.push(String::from(from));
    hold.push(String::from(to));
    for (i, record) in records.iter().enumerate() {
        if inside(from, record) {
            picked.push(i);
            if live(record) {
                hold.push(record.dir.clone());
            }
        }
    }
    Inside { records: picked, hold }
}

fn map_record(from: &str, to: &str, record: &WtRec) -> WtMapped {
    WtMapped {
        source_root: mapped(from, to, &record.source_root),
        dir: mapped(from, to, &record.dir),
        prep_root: mapped_opt(from, to, &record.prep_root),
        managed_dir: mapped_opt(from, to, &record.managed_dir),
        manifest_file: mapped_opt(from, to, &record.manifest_file),
        backup_dir: mapped_opt(from, to, &record.backup_dir),
        log_file: mapped_opt(from, to, &record.log_file),
    }
}

/// `mapWorktree` for the picked records: every path through the map, an absent optional path stays absent.
pub fn map_worktrees(from: &str, to: &str, records: &[WtRec], picked: &[usize]) -> Vec<WtMapped> {
    let mut out: Vec<WtMapped> = Vec::new();
    for &i in picked {
        out.push(map_record(from, to, &records[i]));
    }
    out
}

/// The settings-key conflict: some key inside `from` moves to a different key that another key already holds (samePath on
/// linux is byte equality; the quadratic scan of Lair is kept, the mapped key is computed once per key).
pub fn settings_conflict(from: &str, to: &str, keys: &[String]) -> bool {
    for key in keys {
        if within(from, key) {
            let moved = mapped(from, to, key);
            if moved != *key {
                for other in keys {
                    if *other == moved {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub struct Move { pub from_dir: String, pub to_dir: String, pub on_disk: bool, pub conflict: bool }
pub struct Picked { pub conflict: bool, pub keep: Vec<usize> }

/// The first archive pick: any conflict rejects; else the moves that exist on disk become the job's archives.
pub fn first_archives(moves: &[Move]) -> Picked {
    let mut keep: Vec<usize> = Vec::new();
    for (i, mv) in moves.iter().enumerate() {
        if mv.conflict {
            return Picked { conflict: true, keep: Vec::new() };
        }
        if mv.on_disk {
            keep.push(i);
        }
    }
    Picked { conflict: false, keep }
}

/// The archive merge after quiesce: any conflict rejects; else the existing moves whose old dir is not yet in the job
/// (nor kept earlier in this pass) are appended in order.
pub fn merge_archives(job_from: &[String], again: &[Move]) -> Picked {
    for mv in again {
        if mv.conflict {
            return Picked { conflict: true, keep: Vec::new() };
        }
    }
    let mut keep: Vec<usize> = Vec::new();
    for (i, mv) in again.iter().enumerate() {
        if !mv.on_disk {
            continue;
        }
        let mut known = false;
        for from in job_from {
            if *from == mv.from_dir {
                known = true;
                break;
            }
        }
        if !known {
            for &k in &keep {
                if again[k].from_dir == mv.from_dir {
                    known = true;
                    break;
                }
            }
        }
        if !known {
            keep.push(i);
        }
    }
    Picked { conflict: false, keep }
}

pub struct Unman { pub root: String, pub path: String }
pub struct Repo { pub source_root: String, pub worktree_dirs: Vec<String> }
pub struct Repos { pub repos: Vec<Repo>, pub repair_ran: bool }

/// Index of the repo group of `source_root` (samePath = byte equality), added when new.
fn repo_of(roots: &mut Vec<String>, source_root: String) -> usize {
    for (i, root) in roots.iter().enumerate() {
        if *root == source_root {
            return i;
        }
    }
    roots.push(source_root);
    roots.len() - 1
}

/// Adds `dir` to group `owner` unless that group already holds it.
fn add_dir(owners: &mut Vec<usize>, dirs: &mut Vec<String>, owner: usize, dir: String) {
    for (i, held) in dirs.iter().enumerate() {
        if owners[i] == owner && *held == dir {
            return;
        }
    }
    owners.push(owner);
    dirs.push(dir);
}

/// The repair groups: live 'worktree' records among the picked ones (mapped), then the unmanaged worktrees under their
/// own root, grouped by source root in first-seen order. The groups are built in two passes (roots, then the dirs per
/// root) because a record in a Vec cannot be changed in place (MAIN-RI1).
pub fn repair_groups(from: &str, to: &str, records: &[WtRec], picked: &[usize], unmanaged: &[Unman]) -> Repos {
    let mut roots: Vec<String> = Vec::new();
    let mut owners: Vec<usize> = Vec::new();
    let mut dirs: Vec<String> = Vec::new();
    for &i in picked {
        let record = &records[i];
        if live(record) && record.kind == WtKind::Worktree {
            let owner = repo_of(&mut roots, mapped(from, to, &record.source_root));
            add_dir(&mut owners, &mut dirs, owner, mapped(from, to, &record.dir));
        }
    }
    for item in unmanaged {
        let owner = repo_of(&mut roots, item.root.clone());
        add_dir(&mut owners, &mut dirs, owner, mapped(from, to, &item.path));
    }
    let mut repos: Vec<Repo> = Vec::new();
    for (r, root) in roots.iter().enumerate() {
        let mut worktree_dirs: Vec<String> = Vec::new();
        for (i, dir) in dirs.iter().enumerate() {
            if owners[i] == r {
                worktree_dirs.push(dir.clone());
            }
        }
        repos.push(Repo { source_root: root.clone(), worktree_dirs });
    }
    let repair_ran = !dirs.is_empty();
    Repos { repos, repair_ran }
}

fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\n' || b == 11 || b == 12 || b == b'\r'
}

/// The repair output cut: `out.trim().slice(0, 500)` in UTF-16 units. The trim is ASCII whitespace (README KD-3) and a
/// character that would straddle unit 500 is dropped whole (KD-5).
pub fn repair_out(out: &str) -> String {
    let bytes = out.as_bytes();
    let mut lo = 0;
    let mut hi = bytes.len();
    while lo < hi && is_blank(bytes[lo]) {
        lo += 1;
    }
    while hi > lo && is_blank(bytes[hi - 1]) {
        hi -= 1;
    }
    let mut at = lo;
    let mut units = 0;
    while at < hi {
        let lead = bytes[at];
        let (step, width) = if lead < 0x80 { (1, 1) } else if lead < 0xE0 { (2, 1) } else if lead < 0xF0 { (3, 1) } else { (4, 2) };
        if units + width > 500 {
            break;
        }
        units += width;
        at += step;
    }
    String::from(&out[lo..at])
}

/// The session id union: the plan's ids, then the picked records' session ids, first seen.
pub fn session_union(plan_ids: &[String], records: &[WtRec], picked: &[usize]) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for id in plan_ids {
        if seen.insert(id.as_str()) {
            out.push(id.clone());
        }
    }
    for &i in picked {
        for id in &records[i].session_ids {
            if seen.insert(id.as_str()) {
                out.push(id.clone());
            }
        }
    }
    out
}

pub struct FolderRow { pub path: Option<String> }

/// The session folders inside `from`: rows with a path within it.
pub fn folders_within(from: &str, folders: &[FolderRow]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for (i, folder) in folders.iter().enumerate() {
        if within_opt(from, &folder.path) {
            out.push(i);
        }
    }
    out
}

pub struct Remap { pub changed: bool, pub keys: Vec<String>, pub sources: Vec<usize> }

/// The rule-target remap: only when some key maps to a different key, then the mapped keys in first-seen order. Two keys that
/// map to one key collapse like Object.fromEntries: the first position stays and the last input key's value wins, so
/// `sources[k]` is the index of the input key whose value the output key k carries (README KD-6).
pub fn rule_targets(from: &str, to: &str, keys: &[String]) -> Remap {
    let mut moved: Vec<String> = Vec::new();
    let mut sources: Vec<usize> = Vec::new();
    let mut changed = false;
    for (k, key) in keys.iter().enumerate() {
        let next = mapped(from, to, key);
        if next != *key {
            changed = true;
        }
        match moved.iter().position(|held| *held == next) {
            Some(p) => sources[p] = k,
            None => {
                moved.push(next);
                sources.push(k);
            }
        }
    }
    if !changed {
        return Remap { changed: false, keys: Vec::new(), sources: Vec::new() };
    }
    Remap { changed: true, keys: moved, sources }
}

// ------------------------------------------------------------------ failure and recovery tables
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobStage { Started, Renamed, Archive, Linking, Links, Db }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Recover { Finished, Rollback, RollbackRename, Locate, Keep }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Abandon { LocateKept, LocateNeeded, RethrowClean, RollbackKept, RenameRollbackFailed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thrown { Original, RepairKept, RollbackFailed, RollbackFailedRepairKept }
pub struct PlainOut { pub remove_job: bool, pub thrown: Thrown }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notice { Recovered, RecoveredRenamed, RollbackIncomplete, RecoverLocate, RecoverKept, RecoverRolledBack, RolledBack }
pub struct NoticeOut { pub notice: Notice, pub remove_job: bool }
pub struct Steps { pub reverse_rename: bool, pub rollback: bool }

fn past_repair(stage: JobStage) -> bool {
    stage == JobStage::Linking || stage == JobStage::Links
}

/// abandonRename, first fs question: is the reverse rename (to -> from) tried (not after repair started, only when the new
/// path alone is present)?
pub fn needs_reverse(stage: JobStage, to_present: bool, from_present: bool) -> bool {
    !past_repair(stage) && to_present && !from_present
}

/// abandonRename after `rollbackArchives` (`failures` left) and the reverse rename (`reversed_ok`, read only when it ran).
pub fn abandon_rename(stage: JobStage, failures: usize, to_present: bool, from_present: bool, reversed_ok: bool) -> Abandon {
    if past_repair(stage) {
        if failures > 0 {
            return Abandon::LocateKept;
        }
        return Abandon::LocateNeeded;
    }
    let reversed = if to_present && !from_present { reversed_ok } else { from_present && !to_present };
    if reversed && failures == 0 {
        return Abandon::RethrowClean;
    }
    if reversed {
        return Abandon::RollbackKept;
    }
    Abandon::RenameRollbackFailed
}

/// abandon (not renaming) after `rollbackArchives`: the record goes only when nothing is left; what is thrown follows
/// the failures and whether repair already ran.
pub fn abandon_plain(failures: usize, repair_kept: bool) -> PlainOut {
    if failures > 0 {
        return PlainOut { remove_job: false, thrown: if repair_kept { Thrown::RollbackFailedRepairKept } else { Thrown::RollbackFailed } };
    }
    PlainOut { remove_job: true, thrown: if repair_kept { Thrown::RepairKept } else { Thrown::Original } }
}

/// Which fs steps the start recovery runs for `action` (recover / recoverRename).
pub fn recover_steps(rename: bool, action: Recover) -> Steps {
    if action == Recover::Finished || (rename && action == Recover::Keep) {
        return Steps { reverse_rename: false, rollback: false };
    }
    Steps { reverse_rename: rename && action == Recover::RollbackRename, rollback: true }
}

/// The notice and the job record fate after the steps ran (`failures` left, `reversed_ok` the reverse rename result).
pub fn recover_notice(rename: bool, action: Recover, failures: usize, reversed_ok: bool) -> NoticeOut {
    if action == Recover::Finished {
        return NoticeOut { notice: if rename { Notice::RecoveredRenamed } else { Notice::Recovered }, remove_job: true };
    }
    if rename && action == Recover::Keep {
        return NoticeOut { notice: Notice::RecoverKept, remove_job: false };
    }
    if rename && action == Recover::RollbackRename && !reversed_ok {
        return NoticeOut { notice: Notice::RecoverKept, remove_job: false };
    }
    if failures > 0 {
        return NoticeOut { notice: Notice::RollbackIncomplete, remove_job: false };
    }
    if rename && action == Recover::Locate {
        return NoticeOut { notice: Notice::RecoverLocate, remove_job: true };
    }
    NoticeOut { notice: if rename { Notice::RecoverRolledBack } else { Notice::RolledBack }, remove_job: true }
}
