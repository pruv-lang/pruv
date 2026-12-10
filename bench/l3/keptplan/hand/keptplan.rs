// LMAP-ABT hand Rust: Lair dc75b4738 src/backend/kept-restore.ts 8-116, the decision half (the same-state test, the
// per-turn refusals and flags of the restore plan, the per-path ladder, the write steps, the trash expectation).
// The host keeps store.probe / store.read, place, the plan hash, the work map, the path merge and sort, the wire texts,
// and compares the blobs (the blob_eq_* flags). root.pruv follows this file function by function.

// a kept path state
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Absent, File, Skipped, Exec, Link }

// what one turn's checkpoint slot says
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot { pub moved: bool, pub has_snapshot: bool, pub has_concurrent: bool, pub overflow: bool, pub mixed: bool }

// one step of the turn loop: a refusal, or the shared / mixed flags folded so far
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TurnStep { OtherFolder, Snapshots, Go(bool, bool) }

// before the probe
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pre { ProtectMissing, Probe }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action { Trash, Write }

// why a row is protected, in the order the plan picks it
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason { Shared, Mixed, Unknown, Changed }

// the plan row of one path
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict { Nothing, Missing, ReadFailed, Trash, Restore, Protect(Action, Reason) }

// a planned work item, as far as the write reads it
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Item { pub action: Action, pub before: Kind }

// the write before the blob read
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate { Changed, Pending, Missing, ReadBlob }

// the write after the blob read
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WriteEnd { ReadFailed, PlaceFailed, Written }

// lines 10-13: `b` None is an undefined right side
pub fn same(a: Kind, b: Option<Kind>, blob_equal: bool) -> bool {
    if a == Kind::Absent {
        return b == Some(Kind::Absent);
    }
    a != Kind::Skipped && b == Some(a) && blob_equal
}

// lines 43-48: `slot` None is a turn without a checkpoint
pub fn turn_step(slot: Option<Slot>, shared_in: bool, mixed_in: bool) -> TurnStep {
    match slot {
        Some(s) => {
            if s.moved {
                return TurnStep::OtherFolder;
            }
            if s.has_snapshot {
                return TurnStep::Snapshots;
            }
            TurnStep::Go(shared_in || s.has_concurrent || s.overflow, mixed_in || s.mixed)
        }
        None => TurnStep::Go(shared_in, mixed_in),
    }
}

// lines 66-69
pub fn item_pre(before: Option<Kind>, before_safe: bool) -> Pre {
    if before == None || before == Some(Kind::Skipped) || !before_safe {
        return Pre::ProtectMissing;
    }
    Pre::Probe
}

// lines 72-81: true when the host must read the before blob
pub fn need_read(before: Kind, state: Kind, blob_eq_before: bool) -> bool {
    if same(state, Some(before), blob_eq_before) {
        return false;
    }
    if state == Kind::Skipped {
        return false;
    }
    before != Kind::Absent
}

// lines 72-89
pub fn item_verdict(before: Kind, state: Kind, blob_eq_before: bool, blob_readable: bool, after: Option<Kind>, blob_eq_after: bool, shared: bool, mixed: bool) -> Verdict {
    if same(state, Some(before), blob_eq_before) {
        return Verdict::Nothing;
    }
    if state == Kind::Skipped {
        return Verdict::ReadFailed;
    }
    if before != Kind::Absent && !blob_readable {
        return Verdict::Missing;
    }
    let mut action = Action::Write;
    if before == Kind::Absent {
        action = Action::Trash;
    }
    if shared {
        return Verdict::Protect(action, Reason::Shared);
    }
    if mixed {
        return Verdict::Protect(action, Reason::Mixed);
    }
    if after == None || after == Some(Kind::Skipped) {
        return Verdict::Protect(action, Reason::Unknown);
    }
    if !same(state, after, blob_eq_after) {
        return Verdict::Protect(action, Reason::Changed);
    }
    if before == Kind::Absent {
        return Verdict::Trash;
    }
    Verdict::Restore
}

// lines 101-104: `item` None is a path the plan did not queue; `current` is the state the plan saw
pub fn write_gate(item: Option<Item>, probe: Kind, current: Kind, blob_eq_current: bool) -> Gate {
    match item {
        Some(i) => {
            if !same(probe, Some(current), blob_eq_current) {
                return Gate::Changed;
            }
            if i.action == Action::Trash {
                return Gate::Pending;
            }
            if i.before == Kind::Absent || i.before == Kind::Skipped {
                return Gate::Missing;
            }
            Gate::ReadBlob
        }
        None => Gate::Changed,
    }
}

// lines 105-108
pub fn write_end(bytes_ok: bool, place_failed: bool) -> WriteEnd {
    if !bytes_ok {
        return WriteEnd::ReadFailed;
    }
    if place_failed {
        return WriteEnd::PlaceFailed;
    }
    WriteEnd::Written
}

// lines 111-115: true when an expectation is returned
pub fn trash_expect(state: Kind, item: bool, current: Kind, blob_eq_current: bool) -> bool {
    if state == Kind::Absent || state == Kind::Skipped {
        return false;
    }
    item && same(state, Some(current), blob_eq_current)
}
