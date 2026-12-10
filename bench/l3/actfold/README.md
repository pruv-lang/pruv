# actfold — LMAP-DW / LMAP-ABQ: a delegation's worker activity fold

Port of Lair `src/backend/delegation-activity.ts` at commit **dc75b4738**. Written hand-first: `hand/actfold.rs` came
first, `root.pruv` has the same types and fns in the same order, with contracts that pin boundary values (SEEN_MAX, the
300-detail cap, empty input, `dropped`, ignored events, the cut ends at 0 and at the full text). LMAP-ABQ (2026-12-11)
moved the pin and reshaped both to Rust types (enums, record vectors, `Option`); no output changed.

## Pieces

| Lair dc75b4738 | Here | Notes |
|---|---|---|
| `delegation-activity.ts:8` `SEEN_MAX = 10_000` | `seen_max()` | constants as fns (`pub const` is not exported, LMAPAL-G2) |
| `delegation-types.ts:66-68` `DELEGATION_ACTIVITY_MAX` / `_TARGET_MAX` / `_OUTPUT_MAX` | `activity_max()` 300, `target_max()` 500, `output_max()` 600 | |
| `schedule-lists.ts:19-20` `WORKER_ACTIVITY_KINDS` / `_STATES` | `enum Kind`, `enum State` | variant order = list order, asserted by `run.py` |
| `createDelegationActivity` 57: `create` 60, `record` 75, `take` 114, `progress` 122, `markDropped` 127 | `fold_activity` | one fold over a delegation's event list; the id -> slot map is a local map keyed by the events' ids (`HashMap<ref str, usize>`) |
| `record` 75: the `slice(0, 200)`, `slice(0, 100)`, `slice(0, 500)`, `slice(-600)` cuts | `cut_head`, `cut_tail`, `last_max()` 200, `tool_max()` 100 | UTF-16 unit cuts as byte positions over UTF-8 (`width`: continuation 0, lead >= 240 counts 2, else 1) |
| `attachActivity` 39 | `attach(total, kept) -> Attach` | `Nothing`, `Summary`, `Details` |

Not ported: `schedule` 67 and `drop` 134 (the notify timer and the run removal), `isRunning`, the outer `runs` map
(one delegation per call here), the ISO `at` stamps.

## Entries

- `fold_activity(events, dropped) -> Fold`: `record` over the events in order (`markDropped` when `dropped`), then
  `take` / `progress`. An event is `Activity { id, kind: Option<Kind>, state: Option<State> }`. `Fold` holds
  - `seen`: per event `Kept(slot)` (a kept detail), `NoDetail` (past 300) or `Ignored` (a new id over SEEN_MAX);
  - `details`: per kept detail, in first-seen order, `Detail { kind, state }`;
  - the summary (`total`, the 7 kind counts, `failed`, `unconfirmed` = started + unknown, `capped`), `tools`, and
    `last: Option<usize>`, the event that set `last`.
  The text fields (tool, target, exitCode, outputTail, outputTruncated, `last`) are copied by the host from the events
  `seen` names, with the cut positions below (`harness.rs`, `lane!`).
- `cut_head(t, units)` / `cut_tail(t, units)`: byte end of `t.slice(0, units)` / byte start of `t.slice(-units)`.
- `attach(total, kept)`.

Where the Pruv differs from the hand: `Fold` carries the 11 `Summary` fields flat, because a nested plain record next
to owned fields in an entry result is refused (LMAPPLAN110-G2). Shared by both, for Pruv's sake: a guard on the stored
slot (map values carry no facts, LMAPDO-V1), an `if > 0` guard before a counter decrement (LMAPABQ-V1), and counters
in a `Vec<usize>` made by `zeros` (no `[usize]` array, LMAPABQ-V2).

## Intent / bug / accident

- Intent (kept): the first state of an id is its state (missing = `unknown`), a later `started` never moves a non-started
  state back; a missing kind is `other`, a later event without a kind keeps it; `tools` and `last` move only on a new id;
  past SEEN_MAX new ids are ignored and set `capped`; past 300 a new id is counted but gets no detail and sets `capped`;
  `markDropped` sets `capped`; `attachActivity` adds nothing when total is 0.
- **KD-1 (bug, judged by spec):** `slice(0, n)` / `slice(-n)` cut UTF-16 units, so a cut through a surrogate pair keeps a
  lone surrogate (it encodes as `EF BF BD` when the text goes out as UTF-8). The port cuts on code point boundaries:
  the spec (`spec.ts`, made by `run.py`) replaces the six cuts with `headCut` / `tailCut`, which drop the lone half;
  both lanes must equal the spec. Cases where the TS and the spec differ are counted as KD-1 hits.
- Accident: none found.

## How to run

```
python3 bench/l3/actfold/run.py                    # structure, cases, mutants (Lair repo: LAIR_REPO, default ~/Projects/lair)
python3 bench/l3/actfold/run.py --only cases       # or structure / mutants / perf
python3 bench/l3/actfold/run.py --perf             # also the perf smoke
python3 bench/l3/actfold/run.py --lair-copy DIR    # DIR/src/... holding the three judged files at the pinned commit
```

On the PC Linux lane make the copy first (`python3 work/gapfix14c7/prep_lair_copy.py bench/l3/actfold`), then
`bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/actfold/run.py --perf --lair-copy
bench/l3/actfold/gapfix14c7_lair'`. The compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`.
`run.py` takes the judged lines by number, checks their sha256, builds the judge's `activity.ts` and `spec.ts` (the
cut helpers and the KD-1 replacements are host-side text in `run.py`, not Lair lines) and compares every case line on
rs/rust and rs/llvm.

## Results (2026-12-11, LMAP-ABQ)

- Cases (Mac): 3,619 = 36 fixed + 3,583 generated (same generators and seed as the first port); 3,050 folds, 565 cut
  cases, 4 `attach` cases; 87,791 events. 0 unexplained differences, hand and Pruv, rs/rust and rs/llvm. KD-1: 168 cut
  cases + 704 folds.
- Mutants (Mac): 14 / 14 killed; 13 by cases (2 of them by a runner panic), 6 rejected by the verifier.
  `ignored_not_capped` is killed only by the verifier (`Ignored` in `seen` implies `capped`): at run time the detail
  cap has set `capped` long before SEEN_MAX.
- Structure vs hand: 0 (7 types, 14 fns; per fn the same loops, ifs, matches, arms, returns, pushes and map inserts),
  apart from the flattened `Summary`.

Perf smoke (PC Linux, 9 alternating rounds, one run; ratio and values are Pruv / hand):

| back end | cell | time | allocs | peak heap B | max RSS KB |
|---|---|---|---|---|---|
| rs/rust | fold tiny (1 event) | 1.007x | 7 / 7 | 292 / 292 | 11612 / 11612 |
| rs/rust | fold M (10,000) | 1.005x | 48 / 48 | 614512 / 614512 | 11612 / 11612 |
| rs/rust | fold L (1,000,000) | 1.043x | 56 / 56 | 25608304 / 25608304 | 120388 / 120384 |
| rs/llvm | fold tiny | 0.915x | 9 / 7 | 632 / 292 | 11500 / 11500 |
| rs/llvm | fold M | 1.570x | 50 / 48 | 1180728 / 614512 | 11500 / 11500 |
| rs/llvm | fold L | 1.422x | 58 / 56 | 26739768 / 25608304 | 122272 / 120396 |

rs/llvm causes (read from the `.ll` and the binding, not split by a profile): a binding shim call per `vec_get` of the
host-view events (GAPFIX27-R3), the runtime string map's 40 B entries (LMAPABM-P5, LMAPDJ-M1), and `Detail` being 16 B
in LLVM (2 B in Rust), converted on return. Rows LMAPABQ-P1..P6.

## Results (2026-12-05, history: the first port, flat `Vec<i64>` shape, pin b64726c5)

- Cases (PC Linux lane): 3,583 (560 `C` cut cases, 3,023 `F` folds incl. edge folds at 299-305 ids and 9,999-10,003 ids;
  56,866 events), 0 unexplained differences on rs/rust and rs/llvm; KD-1 166 C + 704 F cases.
- Mutants (Mac, PC lane busy exit 91): 13, all killed — 7 by cases (`no_cap_flag`, `default_state`, `no_started_guard`,
  `kind_no_move`, `dup_counts_tool`, `last_on_dup`, `unconfirmed`), `tail_start` by a runner panic (cut inside a char),
  5 rejected by the verifier (`seen_cap` invariant, `width_astral` / `head_ge` / `attach_kept` ensures, `detail_cap_le`
  verify_unknown on the `< 300` per-event ensures).
- Structure vs hand: 0 (17 fns in the same order; `fold_activity` 3 loops / 1 map insert / 15 output pushes, the cuts
  1 loop each, the same in both).

Perf, smoke, loaded (Mac, 1-min load 13-16; median ns; ratio Pruv / hand; allocs per round Pruv / hand):

| Cell | rs/rust ratio | rs/rust allocs | rs/llvm ratio | rs/llvm allocs |
|---|---|---|---|---|
| fold M 10,000 events / 5,000 ids | 0.98-1.0 (runner reruns) | 5,029 / 5,029 | 1.37-1.39 | 10,013 / 5,029 |
| fold L 1,000,000 events (SEEN_MAX, 300 cap) | 1.08-1.18 | 10,036 / 10,036 | 2.50-2.65 | 20,020 / 10,036 |

rs/rust: smoke only, counted in REMEAS-2. The first `run.py --only perf` pass read M at 2.13-2.25 on a freshly built
runner; the same runner run again read 0.94-0.99 three times (same generated body as hand, equal allocs), so that cell
is not a Pruv cost. rs/llvm L >= 1.5x: one extra allocation per new key (20,020 vs 10,036), the native string table's
node per entry — LMAPDJ-M1 / LMAPDO-G1, being fixed by LG-MAP-L2; off the gate. rs/llvm M 1.37-1.39 (< 1.5x, same
cause): smoke only.

## Perf (PC Linux, REMEAS-2, K=5; history, first-port shape)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | fold n=10000 | 0.986 (0.959-1.276) | noise band (under median) |
| rs/rust | fold n=1000000 | 1.086 (1.064-1.102) | over hand in every run |
| rs/llvm | fold n=10000 | 1.233 (0.867-1.246) | noise band (over median) |
| rs/llvm | fold n=1000000 | 0.991 (0.977-1.026) | noise band (under median) |
