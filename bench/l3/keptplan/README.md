# Kept-file restore plan: per-path verdict ladders

This piece ports the decision half of Lair `src/backend/kept-restore.ts` at commit `dc75b4738` (read only via
`git show`), lines 8-116: the same-state test, the turn loop of the restore plan, the per-path ladder, the two write
steps and the trash expectation. `run.py` asserts the range by line number and sha256; the Node judge runs those lines
for real (types stripped; the constructor's parameter properties are rewritten to plain assignments, the only edit) with
a fake store / `wire` / `keptPath`. Fake probes and reads are counted, so the judge also checks *when* the host must
probe and read.

Host (not ported): the plan hash, `store.probe` / `store.read`, `place`, the wire texts, the work map, the turn slice,
the path merge and sort, `keptPath` and `safeParts` (answers passed as flags). Blob equality is a host flag.

## Types

| Type | Values |
| --- | --- |
| `Kind` | `Absent`, `File`, `Skipped`, `Exec`, `Link`; a state that may be undefined is `Option<Kind>` |
| `Slot` | record of `moved`, `has_snapshot`, `has_concurrent`, `overflow`, `mixed` (one turn's checkpoint) |
| `TurnStep` | `OtherFolder`, `Snapshots`, `Go(shared, mixed)` |
| `Pre` | `ProtectMissing`, `Probe` |
| `Action` | `Trash`, `Write` |
| `Reason` | `Shared`, `Mixed`, `Unknown`, `Changed` (picked in this order) |
| `Verdict` | `Nothing`, `Missing`, `ReadFailed`, `Trash`, `Restore`, `Protect(action, reason)` |
| `Item` | record of `action`, `before` (a queued write, as far as the write reads it) |
| `Gate` | `Changed`, `Pending`, `Missing`, `ReadBlob` |
| `WriteEnd` | `ReadFailed`, `PlaceFailed`, `Written` |

## Entries

| Entry | Lines | Result |
| --- | --- | --- |
| `same(a, b: Option<Kind>, blob_equal)` | 10-13 | whether the two states are the same |
| `turn_step(slot: Option<Slot>, shared_in, mixed_in)` | 43-48 | a refusal, or the flags folded so far |
| `item_pre(before: Option<Kind>, before_safe)` | 66-69 | protect without a probe, or probe |
| `need_read(before, state, blob_eq_before)` | 72-81 | whether the host must read the before blob |
| `item_verdict(before, state, blob_eq_before, blob_readable, after: Option<Kind>, blob_eq_after, shared, mixed)` | 72-89 | the plan row |
| `write_gate(item: Option<Item>, probe, current, blob_eq_current)` | 101-104 | the write before the blob read |
| `write_end(bytes_ok, place_failed)` | 105-108 | the write after the blob read |
| `trash_expect(state, item: bool, current, blob_eq_current)` | 111-115 | whether an expectation is returned |

The write path is staged (`write_gate` -> host read -> `write_end`) because the read and the placement are side effects
the TypeScript runs only when the earlier step passed. The plan is staged the same way (`item_pre` -> probe ->
`need_read` -> read -> `item_verdict`). Pruv takes enums and records by value, and so does the hand Rust
(LMAPPLAN176-G1).

## Known differences (KD)

- KD-1: `before_safe` false on the second `safeParts` call is a defensive re-check (the same pure function answered true
  on the first call); the judge reaches it with a stateful fake, the entry keeps the branch because the oracle reaches it.
- KD-2: the plan shows only the winning reason (shared before mixed), so the turn-step judge projects
  `TurnStep::Go(shared, mixed)` to `Shared`, else `Mixed`, else `Clean`.
- KD-3: the plan hash, item order and the entry merge across turns are host steps (no judge for them here).

## Run

`python3 run.py [--only cases|mutants|structure|perf] [--no-verify] [--lair-copy DIR] [--rounds N]`

The Lair checkout is `$LAIR_REPO` (default `~/Projects/lair`). A machine without it takes `--lair-copy DIR` (a folder
holding the judged file at the pinned commit, made by `work/gapfix14c7/prep_lair_copy.py bench/l3/keptplan`). The
compiler is `$PRUVC_RS`, else `pruvc-rs/target/release/pruvc`. `--only structure` compares types, signatures and
per-function branch counts of `root.pruv` against `hand/keptplan.rs`.

## Results (2026-12-11, base 6f27c1be)

- Structure: 0 differences (10 types, 8 fns).
- Cases (Mac): 6095 (5005 exhaustive table, 90 boundary, 1000 random); hand, rs/rust and rs/llvm 0 differences.
- Mutants (Mac): 24, none survived on either back end. With verification 21 are rejected by the compiler and 3 detected
  by cases; with `--no-verify` all 24 are detected by cases.
- Perf smoke (PC Linux, 9 alternating rounds, 1-min load under 0.2). Time = Pruv / hand. Allocations 0 / 0, peak heap
  0 / 0 and max RSS 1.000 in every cell. Rows over 1.0x: GAPS LMAPABT-P1..P6.

| cell | rs/rust | rs/llvm |
|---|---|---|
| item_verdict tiny | 0.988 | 1.671 |
| write_gate tiny | 1.000 (1.0004) | 1.508 |
| item_verdict M | 0.983 | 1.837 |
| turn_step tiny | 1.009 | 1.360 |

Cause of the rs/llvm cells: the bindings turn enum and record params into i64 words and decode the result from out
words. For `item_verdict` the binding function also stays a real call in the host loop, while the hand function is
inlined.

## History: REMEAS-11 perf of the earlier i64-code shape (PC Linux, K=5)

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
