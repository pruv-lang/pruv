// LMAP-O / LMAP-ADN hand Rust (written first): the flow-control helpers `capOf`, `owed`, `holds`, `behind` and the
// size-owner order `better` of terminal/runtime.ts (Lair dc75b4738). No IO. root.pruv has the same types and
// functions in the same order.
#![allow(dead_code)]

pub const WINDOW_CAP: usize = 1024 * 1024;
pub const REMOTE_CAP: usize = 256 * 1024;
pub const WINDOW_HOLD_RESUME: usize = 256 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Window, Desktop, Phone }

/// The scalar part of a TS `Viewer` that the helpers read; `conn.shown` is the `shown` field. Byte counts are `usize`,
/// `Date.now()` stamps `u64`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Viewer {
    pub kind: Kind,
    pub visible: bool,
    pub shown: bool,
    pub syncing: bool,
    pub held_size: usize,
    pub unacked: usize,
    pub snapshot: usize,
    pub last_input: u64,
    pub attached_at: u64,
}

/// `capOf`: the flow cap of a viewer.
pub fn cap_of(viewer: Viewer) -> usize {
    if viewer.kind == Kind::Window { WINDOW_CAP } else { REMOTE_CAP }
}

/// `owed`: sent but not acknowledged, without the snapshot part (`snapshot <= unacked`, what `ack` keeps).
pub fn owed(viewer: Viewer) -> usize {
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
