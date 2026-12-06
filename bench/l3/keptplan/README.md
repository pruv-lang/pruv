# Kept-file restore plan: per-path verdict ladders

This LMAP-OE piece ports the pure parts of Lair `src/backend/kept-restore.ts` at commit `33d3e35c` (read only via
`git show`; unchanged at Lair HEAD `ea9c703a`). Pinned lines: `same` 10-13, `plan` 25-94 (turn gate 43-48, per-path
ladder 66-90), `write` 96-109, `trashExpectation` 111-115. The Node judge pins lines 8-116 by sha256 plus four anchor
lines, runs the real `KeptRestore` class (types stripped; the constructor's parameter properties are rewritten to plain
assignments, the only edit) with a fake store / `wire` / `keptPath`, and compares every entry. Fake probes and reads are
counted, so the judge also checks *when* the host must probe and read.

Host (not ported): `createHash` / `JSON.stringify` (plan hash), `store.probe` / `store.read`, `place`, `WireError` /
`wire` / `wireKo` texts, the work `Map`, `turns.slice(index)`, `[...paths].sort()` (UTF-16 order, host), `keptPath` and
`safeParts` (answers passed as flags), the merge `entries.get(path)?.before ?? entry.before` across turns.

## Encoding (kind codes: absent 0, file 1, skipped 2, exec 3, link 4; blob equality is a host flag)

| Entry | Result |
| --- | --- |
| `kept_same(a_kind, b_present, b_kind, blob_equal)` | 1 when `same(a, b)` |
| `kept_turn_step(slot_present, moved, has_snapshot, has_concurrent, overflow, slot_mixed, shared_in, mixed_in)` | -1 other folder / worktree, -2 snapshots, else `shared + 2 * mixed` |
| `kept_item_pre(has_before, before_kind, before_safe)` | 1 = protect (missing note), no probe; 0 = probe |
| `kept_need_read(before_kind, state_kind, blob_eq_before)` | 1 = host must `store.read` the before blob |
| `kept_item_verdict(...)` | `group*100 + action*10 + reason`: 0 nothing, 105 missing, 106 read-failed, 200 trash, 300 restore, 111-114 / 121-124 protect (action 1 trash / 2 write; reason 1 shared, 2 mixed, 3 unknown, 4 changed) |
| `kept_write_gate(has_item, probe_kind, current_kind, blob_eq_current, action, before_kind)` | 0 changed, 1 pending, 2 missing, 9 read the blob |
| `kept_write_end(bytes_ok, place_failed)` | 3 read-failed, 4 place text, 5 written |
| `kept_trash_expect(state_kind, has_item, current_kind, blob_eq_current)` | 1 when an expectation is returned |

The write path is staged (`gate` -> host read -> `end`) because `store.read` and `place` are side effects the TypeScript
runs only when the earlier step passed. The plan is staged the same way (`pre` -> probe -> `need_read` -> read ->
`verdict`).

## Known differences (KD)

- KD-1: `before_safe` false on the second `safeParts` call is a defensive re-check (the same pure function answered true
  on the first call); the judge reaches it with a stateful fake, the entry keeps the branch because the oracle reaches it.
- KD-2: the plan shows only the winning reason (shared before mixed), so the turn-step judge projects `shared + 2 * mixed`
  to `shared ? 1 : mixed ? 2 : 0`.
- KD-3: the plan hash, item order and the `entries` merge across turns are host steps (no judge for them here).

## Gaps cited

LMAPJE-P1 / LMAPKR-P1 / LMAPLG-P1 (bool-arg tiny cross-object entry), LMAPKF-C1 (not applicable: no list results),
LMAPIW-P1 / LMAPJW-P1 (not applicable: no constant text entry, no by-value String helper). Entry requires are the kind
ranges only; no per-element `forall`.

## Run

`python3 run.py --lair-copy <dir with src/backend/kept-restore.ts> [--perf --rounds 7]` (the PC has no Lair checkout;
without `--lair-copy` the file is read from `/Users/spica4345/Projects/lair` at `33d3e35c`). Files: `hand/keptplan.rs`,
`root.pruv`, `pruv.json`, `harness.rs`, `judge.mjs`, `run.py`. Hand Rust has no byte walk (flags and codes only), so
nothing is widened to `i64` beyond the entry boundary (LMAPHE-S1).

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 1.5-2.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | item_verdict_tiny | 0.963 (0.959-0.979) | at or under hand |
| rs/rust | write_gate_tiny | 1.011 (0.967-1.031) | noise band (over median) |
| rs/rust | item_verdict_M | 1.001 (0.950-1.037) | noise band (over median) |
| rs/llvm | item_verdict_tiny | 1.707 (1.660-1.724) | over hand in every run |
| rs/llvm | write_gate_tiny | 1.042 (1.033-1.076) | over hand in every run |
| rs/llvm | item_verdict_M | 1.035 (1.018-1.043) | over hand in every run |
