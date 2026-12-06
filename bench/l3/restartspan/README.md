# Restart span (Lair 5d1a968f)

## Pieces

| Lair source | Lines | Entry |
|---|---:|---|
| `src/backend/restart-tool.ts` | 18 | `restart_ask_document_limit` |
| same | 19 | `restart_next_limit` |
| same | 21–22 | `next_ok` |
| same | 24 | `restart_chain_limit` |
| same | 26 | `restart_new_work_tokens` |
| same | 27 | `restart_new_work_requests` |
| same, `restartLengthOf` | 30–43 | `boundary` |
| same, `restartLengthOf` | 44–51 | `length_of` |
| `src/logic/records.ts`, `threadSlot` | 7–9 | Host slot calculation in the judge |

The hand Rust and Pruv functions match in order. The five limit functions appear
first. The host handles description and schema, trimming, `slotOf`, `isUserTurn`,
and `threadSlot`. Kinds are batch 0, new_work 1, and user_asked 2. The host
supplies the UTF-16 unit length of the trimmed next string and per-field integer
flags. The fixture wire preserves JS id equality, including lone surrogate code
units, using an injective host-side encoding into valid UTF-8. It preserves the
empty id sentinel for absent or empty `afterTurnId`.

`boundary` builds a single id-to-position table. The last occurrence of a
duplicate turn id wins. It skips ineligible records and keeps the latest record
on ties at the greatest qualifying turn position. Both sides range-check a
lookup before accepting it. `length_of` counts requests in one forward walk and
finds the latest eligible token reading in a separate backward walk over the
original arrays. A compact boundary supplies the fallback only when there is
no reading. An absent boundary record supplies `post_has = 0`.

LMAP-O judge form uses Node 26 to assert every extracted source line, strip
TypeScript annotations, and run the two Lair functions and the limit constants.
For the intermediate boundary result it also runs the exact function prefix
with a return exposing the chosen indices. The Rust harness derives the
per-field flags from the fixture wire and composes the two entries independently
for each implementation. The oracle expects exact agreement throughout the host
domain. Non-integer tokens are outside that domain. The fixture encoder requires
safe integer token counts and keeps numeric zero distinct from an absent reading.

## Proofs and gaps

- Z3 verifies the five constant values and the full `next_ok` predicate.
- `boundary` proves the two-element result shape, both index ranges, paired
  sentinels, and that a selected record is completed, eligible by kind and has
  a non-empty `afterTurnId`. It does not prove the choice itself: an
  always-`[-1, -1]` result would also satisfy these clauses. The positive
  direction (last duplicate, latest record on a tie, selected id equals the
  turn id) is covered only by the judge and mutants, because `map_get` gives no
  fact about stored values or keys (LMAPDO-V1).
- `length_of` proves the three-element shape, token presence and absent
  payload, the request bound and exact count, the latest eligible reading,
  and the exact fallback in the absence of a reading.
- LMAPDO-G1 is the only structure difference: hand Rust borrows the id, while
  Pruv copies it through `map_key` into the local map. This would use
  LG-BORROW-F. Both `boundary` smoke cells stay off the performance gate.

## Run

```sh
python3 bench/l3/restartspan/run.py --only structure
python3 bench/l3/restartspan/run.py --only cases
python3 bench/l3/restartspan/run.py --only mutants
python3 bench/l3/restartspan/run.py --only perf --rounds 7
```

The default run checks structure, cases, and mutants. Case and mutant runs
read both source files at the pinned commit via `git show` from
`~/Projects/lair`, or accept `--lair-copy DIR` containing both files.
Set `REQ_NODE` for Node 26 and `PRUVC_RS` for the release compiler
when needed. The case set includes fixed edges and 4,000 seeded random
sessions (`--seed` and `--random`).

Performance cells are smoke measurements. Boundary takes 10,000 turns and
1,000 records. Length takes 100,000 turns. The harness alternates which
implementation runs first each round and reports the ratio of Pruv median
time to hand Rust median time per backend.

## Results (2026-12-05, PC Linux lane)

- Structure: 9 functions, same names in the same order.
- Cases: 4,043 fixtures, 0 differences for hand and Pruv on rs/rust and rs/llvm.
- Mutants: 8/8 killed (6 by proof, 2 by the judge).

Perf is smoke only (Pruv / hand median, owed to REMEAS-n; target 1.0x).

| cell | rs/rust | rs/llvm |
|---|---:|---:|
| `boundary` 10,000 turns x 1,000 records | 1.99 | 2.41 |
| `length_of` 100,000 turns | 0.78 | 0.74 |
| `boundary`, temporary hand variant that also copies keys (two runs) | 1.00 / 0.99 | 2.14 / 1.90 |

rs/rust `boundary` is the key copy (LMAPDO-G1): the ratio is 1.0x when hand
copies too. rs/llvm keeps a 1.9-2.1x remainder with equal key ownership; it is
in the native map family (LGMAPL2-M1 / LMAPDJ-M1, compare LMAPFU-P1) and was
not profiled further.

## Perf (PC Linux, REMEAS-2, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | boundary | 1.842 (1.682-1.975) | over hand in every run |
| rs/rust | length_of | 0.730 (0.689-0.757) | at or under hand |
| rs/llvm | boundary | 2.134 (2.024-2.630) | over hand in every run |
| rs/llvm | length_of | 0.741 (0.727-0.784) | at or under hand |

## Perf (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 7.4-8.5 at run start (loaded: 2 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | boundary | 0.993 (0.965-1.026) | noise band (under median) |
| rs/rust | length_of | 0.748 (0.689-0.760) | at or under hand |
| rs/llvm | boundary | 3.653 (3.135-7.859) | over hand in every run |
| rs/llvm | length_of | 0.739 (0.688-0.762) | at or under hand |

## Perf (PC Linux, REMEAS-8, K=5)

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 1.1-1.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | boundary | 0.982 (0.894-0.991) | at or under hand |
| rs/rust | length_of | 0.740 (0.740-0.741) | at or under hand |
| rs/llvm | boundary | 3.339 (3.186-3.760) | over hand in every run |
| rs/llvm | length_of | 0.739 (0.738-0.740) | at or under hand |
