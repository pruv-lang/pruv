// LMAP-O hand Rust (written first): the flow-control helpers `capOf`, `owed`, `holds`, `behind` and the size-owner
// order `better` of terminal/runtime.ts (Lair 657ef63e). No IO. root.pruv has the same structure (README.md has the
// structure table).
#![allow(dead_code, unused_assignments)]

pub const WINDOW_CAP: i64 = 1024 * 1024;
pub const REMOTE_CAP: i64 = 256 * 1024;
pub const WINDOW_HOLD_RESUME: i64 = 256 * 1024;
// JS numbers above 2^53 are not exact; byte counts and Date.now() stay far below.
pub const SAFE_LIMIT: i64 = 9007199254740992;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Window, Desktop, Phone }

/// The scalar part of a TS `Viewer` that the helpers read; `conn.shown` is the `shown` field. A small Copy record,
/// passed by value (as Pruv passes an all-scalar record).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Viewer {
    pub kind: Kind,
    pub visible: bool,
    pub shown: bool,
    pub syncing: bool,
    pub held_size: i64,
    pub unacked: i64,
    pub snapshot: i64,
    pub last_input: i64,
    pub attached_at: i64,
}

/// `capOf`: the flow cap of a viewer.
pub fn cap_of(viewer: Viewer) -> i64 {
    if viewer.kind == Kind::Window { WINDOW_CAP } else { REMOTE_CAP }
}

/// `owed`: sent but not acknowledged, without the snapshot part.
pub fn owed(viewer: Viewer) -> i64 {
    viewer.unacked - viewer.snapshot
}

/// `holds`: a shown host window that is visible holds the shell instead of going stale.
pub fn holds(viewer: Viewer) -> bool {
    viewer.kind == Kind::Window && viewer.visible && viewer.shown
}

/// `behind`: more than 256 KiB behind (held output while syncing, else the owed flow).
pub fn behind(viewer: Viewer) -> bool {
    if viewer.syncing { viewer.held_size > WINDOW_HOLD_RESUME } else { owed(viewer) > WINDOW_HOLD_RESUME }
}

/// `better(a, b)`: the later input, then the visible one, then the later attach; false on a full tie.
pub fn better(a: Viewer, b: Viewer) -> bool {
    if a.last_input != b.last_input {
        return a.last_input > b.last_input;
    }
    if a.visible != b.visible {
        return a.visible;
    }
    a.attached_at > b.attached_at
}

// ---------------------------------------------------------------- harness drivers
// f[at..at+9]: kind (0 window, 1 desktop, 2 phone), visible, shown, syncing (0/1), heldSize, unacked, snapshot,
// lastInput, attachedAt. None outside the domain (README.md, boundary decoding).
fn viewer_of(f: &[i64], at: usize) -> Option<Viewer> {
    let mut kind = Kind::Window;
    if f[at] == 0 {
        kind = Kind::Window;
    } else if f[at] == 1 {
        kind = Kind::Desktop;
    } else if f[at] == 2 {
        kind = Kind::Phone;
    } else {
        return None;
    }
    let (held_size, unacked, snapshot) = (f[at + 4], f[at + 5], f[at + 6]);
    if held_size < 0 || held_size > SAFE_LIMIT || snapshot < 0 || snapshot > unacked || unacked > SAFE_LIMIT {
        return None;
    }
    if f[at + 7] < 0 || f[at + 7] > SAFE_LIMIT || f[at + 8] < 0 || f[at + 8] > SAFE_LIMIT {
        return None;
    }
    Some(Viewer { kind, visible: f[at + 1] == 1, shown: f[at + 2] == 1, syncing: f[at + 3] == 1, held_size, unacked, snapshot,
        last_input: f[at + 7], attached_at: f[at + 8] })
}

/// out = [capOf, owed, holds, behind]; -1 outside the domain, else 0.
pub fn viewer_test(f: &[i64], out: &mut [i64]) -> i64 {
    match viewer_of(f, 0) {
        Some(v) => {
            out[0] = cap_of(v);
            out[1] = owed(v);
            out[2] = if holds(v) { 1 } else { 0 };
            out[3] = if behind(v) { 1 } else { 0 };
            0
        }
        None => -1,
    }
}

/// better(f[0..9], f[9..18]) as 0/1; -1 outside the domain.
pub fn better_test(f: &[i64]) -> i64 {
    match viewer_of(f, 0) {
        Some(a) => match viewer_of(f, 9) {
            Some(b) => if better(a, b) { 1 } else { 0 },
            None => -1,
        },
        None => -1,
    }
}
