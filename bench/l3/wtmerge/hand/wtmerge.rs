// LMAP-UX hand Rust: Lair src/backend/worktrees.ts (8abc683d7) merge entry gates, merge result, merged list cut, step planned cut,
// recovery text cut, reconcile stage table, settleMerging and recheck verdicts. Idiomatic shape: enums, Option, usize, Vec<Struct>.
// KD-4: only ASCII white space is trimmed. KD-8: an astral char that would straddle a UTF-16 cut is dropped.

#[derive(Clone, Debug)]
pub enum Gate { Go(String), Changed, Unresolved, NoChange, MessageNeeded }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish { Recovery, Conflict(usize), Failed, NoChange, Merged }
#[derive(Clone, Debug)]
pub struct Merged { pub source_oid: String, pub result_oid: String, pub squash: bool, pub at: String }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Worktree, Copy }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Creating, Ready, Preparing, Merging, Removed, Broken, SetupFailed, RecoveryNeeded }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rec { pub kind: Kind, pub stage: Stage, pub dir_present: bool, pub registered: Option<bool>, pub link_lost: bool, pub port_overlaps: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why { CopyInterrupted, FolderMissing, CreateUnverified, CreateNotMade, CreateInterrupted }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next { Keep, Revive(bool), Ready, Broken(Why), SetupFailed, Settle }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settle { NoStep, Leftover, CheckFailed, Ready, Landed, Moved }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recheck { NoRecord, Leftover, Before, Landed, SquashLanded, Moved }

fn js_space(b: u8) -> bool { b == b' ' || (9..=13).contains(&b) }

// `text.trim()` on ASCII white space (KD-4)
fn trimmed(s: &str) -> &str {
    let t = s.as_bytes();
    let mut a = 0;
    let mut b = t.len();
    while a < b && js_space(t[a]) { a += 1; }
    while b > a && js_space(t[b - 1]) { b -= 1; }
    &s[a..b]
}

// the largest char boundary r with UTF-16 units(t[..r]) <= max
fn cut_units(t: &str, max: usize) -> usize {
    if t.len() <= max {
        return t.len();
    }
    let mut units = 0;
    for (i, c) in t.char_indices() {
        units += c.len_utf16();
        if units > max {
            return i;
        }
    }
    t.len()
}

pub fn merge_gate(message: &str, head_same: bool, unresolved: bool, dirty: usize, ancestor: bool) -> Gate {
    let m = trimmed(message);
    if m.is_empty() || cut_units(m, 4000) != m.len() || m.as_bytes().contains(&0) {
        return Gate::MessageNeeded;
    }
    if !head_same {
        return Gate::Changed;
    }
    if unresolved {
        return Gate::Unresolved;
    }
    if dirty == 0 && ancestor {
        return Gate::NoChange;
    }
    Gate::Go(m.to_string())
}

pub fn merge_finish(failed: bool, conflicts: usize, undone: bool, result_oid: &Option<String>, source_head: &str) -> Finish {
    if failed {
        if !undone {
            return Finish::Recovery;
        }
        if conflicts > 0 {
            return Finish::Conflict(conflicts);
        }
        return Finish::Failed;
    }
    match result_oid {
        Some(oid) if oid != source_head => Finish::Merged,
        _ => Finish::NoChange,
    }
}

pub fn oid7(oid: &str) -> String {
    oid[..cut_units(oid, 7)].to_string()
}

pub fn merged_list(mut prev: Vec<Merged>, add: Merged) -> Vec<Merged> {
    prev.push(add);
    if prev.len() > 100 {
        let drop = prev.len() - 100;
        prev.drain(..drop);
    }
    prev
}

pub fn step_planned(planned: Vec<String>) -> Option<Vec<String>> {
    if planned.len() <= 500 { Some(planned) } else { None }
}

pub fn recovery_text(why: &str, hint: &str) -> String {
    let mut out = String::new();
    out.push_str(trimmed(why));
    out.push(' ');
    out.push_str(hint);
    let at = cut_units(&out, 1900);
    out.truncate(at);
    out
}

fn live(s: Stage) -> bool {
    matches!(s, Stage::Creating | Stage::Ready | Stage::Preparing | Stage::Merging)
}

pub fn reconcile_step(rec: &Rec) -> Next {
    if rec.kind == Kind::Worktree && rec.stage == Stage::Removed {
        if !rec.dir_present {
            return Next::Keep;
        }
        if rec.registered == Some(true) {
            return Next::Revive(rec.port_overlaps);
        }
        return Next::Keep;
    }
    if !live(rec.stage) {
        return Next::Keep;
    }
    if rec.kind == Kind::Copy {
        if rec.stage == Stage::Creating {
            return Next::Broken(Why::CopyInterrupted);
        }
        if rec.stage == Stage::Ready && !rec.dir_present {
            return Next::Broken(Why::FolderMissing);
        }
        return Next::Keep;
    }
    if rec.stage == Stage::Merging {
        return Next::Settle;
    }
    if rec.stage == Stage::Preparing {
        return Next::SetupFailed;
    }
    if rec.stage == Stage::Ready {
        if !rec.dir_present {
            return Next::Broken(Why::FolderMissing);
        }
        return Next::Keep;
    }
    match rec.registered {
        None => return Next::Broken(Why::CreateUnverified),
        Some(false) => return Next::Broken(Why::CreateNotMade),
        Some(true) => {}
    }
    if rec.link_lost {
        return Next::Broken(Why::CreateInterrupted);
    }
    Next::Ready
}

pub fn settle_step(has_step: bool, leftover: Option<bool>, head_same: Option<bool>, has_head: bool, landed: Option<bool>) -> Settle {
    if !has_step {
        return Settle::NoStep;
    }
    match leftover {
        None => return Settle::CheckFailed,
        Some(true) => return Settle::Leftover,
        Some(false) => {}
    }
    match head_same {
        None => return Settle::CheckFailed,
        Some(true) => return Settle::Ready,
        Some(false) => {}
    }
    if has_head {
        match landed {
            None => return Settle::CheckFailed,
            Some(true) => return Settle::Landed,
            Some(false) => {}
        }
    }
    Settle::Moved
}

pub fn recheck_step(has_step: bool, leftover: bool, head_same: bool, has_head: bool, ancestor: bool, squash_landed: bool) -> Recheck {
    if !has_step {
        return Recheck::NoRecord;
    }
    if leftover {
        return Recheck::Leftover;
    }
    if head_same {
        return Recheck::Before;
    }
    if has_head && ancestor {
        return Recheck::Landed;
    }
    if has_head && squash_landed {
        return Recheck::SquashLanded;
    }
    Recheck::Moved
}
