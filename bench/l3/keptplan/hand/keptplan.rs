// LMAP-OE hand Rust: pure parts of src/backend/kept-restore.ts at Lair 33d3e35c (the per-path restore verdict ladders).
// Host (not ported): store.probe / store.read, place, createHash / JSON.stringify, the work Map, the path sort,
// wire / wireKo texts. Kind codes: absent 0, file 1, skipped 2, exec 3, link 4. Positions here are flags and codes only
// (no byte walk), so nothing is widened to i64 beyond the entry boundary (LMAPHE-S1).

// same (10-13): `a` is the left state, `b` the right one (b_present false = undefined); blob_equal is a host flag.
pub fn kept_same(a_kind: i64, b_present: bool, b_kind: i64, blob_equal: bool) -> i64 {
    if a_kind == 0 {
        return (b_present && b_kind == 0) as i64;
    }
    (a_kind != 2 && b_present && b_kind == a_kind && blob_equal) as i64
}

// plan turn loop (43-48): -1 the slot was made in another folder or worktree, -2 the slot has before / after
// snapshots, else shared + 2 * mixed after folding this slot in.
pub fn kept_turn_step(slot_present: bool, moved: bool, has_snapshot: bool, has_concurrent: bool, overflow: bool,
    slot_mixed: bool, shared_in: bool, mixed_in: bool) -> i64 {
    if slot_present && moved { return -1; }
    if slot_present && has_snapshot { return -2; }
    let shared = shared_in || (slot_present && (has_concurrent || overflow));
    let mixed = mixed_in || (slot_present && slot_mixed);
    shared as i64 + 2 * mixed as i64
}

// plan ladder before the probe (66-69): 1 = protect with the missing note, 0 = probe the path.
pub fn kept_item_pre(has_before: bool, before_kind: i64, before_safe: bool) -> i64 {
    (!has_before || before_kind == 2 || !before_safe) as i64
}

// plan ladder (72-81): 1 when the host must read the before blob (store.read), else 0.
pub fn kept_need_read(before_kind: i64, state_kind: i64, blob_eq_before: bool) -> i64 {
    if kept_same(state_kind, true, before_kind, blob_eq_before) != 0 { return 0; }
    if state_kind == 2 { return 0; }
    (before_kind != 0) as i64
}

// plan ladder (72-89): group * 100 + action * 10 + reason. 0 nothing, 105 protect + missing note, 106 protect +
// read-failed note, else group 1 protect / 2 trash / 3 restore, action 1 trash / 2 write, reason 1 shared / 2 mixed /
// 3 unknown / 4 changed. A trash or restore row has no action or reason digit (200 / 300).
pub fn kept_item_verdict(before_kind: i64, state_kind: i64, blob_eq_before: bool, blob_readable: bool, has_after: bool,
    after_kind: i64, blob_eq_after: bool, shared: bool, mixed: bool) -> i64 {
    if kept_same(state_kind, true, before_kind, blob_eq_before) != 0 { return 0; }
    if state_kind == 2 { return 106; }
    if before_kind != 0 && !blob_readable { return 105; }
    let action = if before_kind == 0 { 1 } else { 2 };
    let reason = if shared { 1 }
        else if mixed { 2 }
        else if !has_after || after_kind == 2 { 3 }
        else if kept_same(state_kind, true, after_kind, blob_eq_after) == 0 { 4 }
        else { 0 };
    if reason != 0 { return 100 + action * 10 + reason; }
    if action == 1 { 200 } else { 300 }
}

// write before the read (101-104): 0 skipped write-changed, 1 pending (trash), 2 skipped write-missing, 9 read the blob.
// action: 1 trash, 2 write.
pub fn kept_write_gate(has_item: bool, probe_kind: i64, current_kind: i64, blob_eq_current: bool, action: i64,
    before_kind: i64) -> i64 {
    if !has_item || kept_same(probe_kind, true, current_kind, blob_eq_current) == 0 { return 0; }
    if action == 1 { return 1; }
    if before_kind == 0 || before_kind == 2 { return 2; }
    9
}

// write after the read (105-108): 3 skipped read-failed, 4 skipped with the place text, 5 written.
pub fn kept_write_end(bytes_ok: bool, place_failed: bool) -> i64 {
    if !bytes_ok { return 3; }
    if place_failed { 4 } else { 5 }
}

// trashExpectation (111-115): 1 when the state is a planned, present, readable one, else 0.
pub fn kept_trash_expect(state_kind: i64, has_item: bool, current_kind: i64, blob_eq_current: bool) -> i64 {
    if state_kind == 0 || state_kind == 2 { return 0; }
    kept_same(state_kind, has_item, current_kind, blob_eq_current)
}
