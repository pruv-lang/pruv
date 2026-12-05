# actfold — LMAP-DW: a delegation's worker activity fold

Port of Lair `src/backend/delegation-activity.ts` at commit **b64726c5** (the file is unchanged up to Lair 57c89a93).
Written hand-first: `hand/actfold.rs` came first, `root.pruv` has the same fns in the same order with contracts that pin
boundary values (SEEN_MAX, the 300-detail cap, empty input, `dropped`, the cut ends at 0 and at the full text).

## Pieces

| Lair b64726c5 | Here | Notes |
|---|---|---|
| `delegation-activity.ts:8` `SEEN_MAX = 10_000` | `seen_max()` | constants as fns (`pub const` is not exported, LMAPAL-G2) |
| `delegation-types.ts:65-67` `DELEGATION_ACTIVITY_MAX` / `_TARGET_MAX` / `_OUTPUT_MAX` | `activity_max()` 300, `target_max()` 500, `output_max()` 600 | |
| `schedule-lists.ts:19-20` `WORKER_ACTIVITY_KINDS` / `_STATES` | codes: kinds read 0, search 1, list 2, command 3, web 4, edit 5, other 6; states started 0, ok 1, error 2, unknown 3 | `kind_count`, `kind_other`, `state_count`, `state_started`, `state_error`, `state_unknown` |
| `createDelegationActivity` 57: `create` 60, `record` 75, `take` 114, `progress` 122, `markDropped` 127 | `fold_activity` | one fold over a delegation's event list; the id -> slot map is a local `HashMap<String, i64>` (`map_get` / `map_insert`, no `map_contains` on rs/llvm) |
| `record` 75: `item.title.slice(0, 200)`, `item.title.slice(0, 100)`, `target.slice(0, 500)`, `outputTail.slice(-600)` | `cut_head`, `cut_tail`, `last_max()` 200, `tool_max()` 100 | UTF-16 unit cuts as byte ends over UTF-8 (`width`: continuation 0, lead >= 240 counts 2, else 1) |
| `attachActivity` 39 | `attach_verdict(total, kept)` | 0 nothing, 1 the summary only, 2 the summary and the details |

Not ported: `schedule` 67 and `drop` 134 (the notify timer and the run removal), `isRunning`, the outer `runs` map
(one delegation per call here), the ISO `at` stamps.

## Entries

- `fold_activity(ids, has_kind, kind, has_state, state, dropped) -> Vec<i64>`: `record` over the events in order
  (`markDropped` when `dropped != 0`), then `take` / `progress`. Packed result:
  - per event: its slot (>= 0, a kept detail), -1 (no kept detail: past 300, or a re-event of one), -2 (a new id over
    SEEN_MAX, ignored);
  - per kept detail (`min(total, 300)`): its final kind, state;
  - then total, the 7 kind counts, failed (`error`), unconfirmed (`started` + `unknown`), capped (0/1), tools, the index
    of the event that set `last` (-1 none).
  The text fields (tool, target, exitCode, outputTail, outputTruncated, `last`) are copied by the host from the events
  the slots name, with the cut ends below (`harness.rs`, the `fold!` macro).
- `cut_head(t, units)` / `cut_tail(t, units)`: byte ends of `t.slice(0, units)` / `t.slice(-units)` (units >= 1).
- `attach_verdict(total, kept)`.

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
python3 bench/l3/actfold/run.py                    # cases, mutants, structure, perf (needs /Users/spica4345/Projects/lair at b64726c5)
python3 bench/l3/actfold/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/actfold/run.py --lair-copy DIR    # DIR/src/backend/delegation-activity.ts, src/shared/delegation-types.ts,
                                                   # src/shared/schedule-lists.ts as they are at b64726c5
```

On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/actfold/run.py --only cases
--lair-copy <copy>'` (exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`. `run.py` asserts the import lines and the five constant lines occur exactly once,
writes `work/lair/activity.ts` (the source after its imports, the constants in front) and `spec.ts` (each of the six
cuts asserted by count), runs `judge.mjs` (Node strips the types) and compares every case line on rs/rust and rs/llvm.

## Results (2026-12-05)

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

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | fold n=10000 | 0.986 (0.959-1.276) | noise band (under median) |
| rs/rust | fold n=1000000 | 1.086 (1.064-1.102) | over hand in every run |
| rs/llvm | fold n=10000 | 1.233 (0.867-1.246) | noise band (over median) |
| rs/llvm | fold n=1000000 | 0.991 (0.977-1.026) | noise band (under median) |
