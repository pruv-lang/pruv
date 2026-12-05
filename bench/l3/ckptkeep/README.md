# LMAP-DI — delegation checkpoint retention (Lair `delegation-retention.ts`, `write-undo.ts`)

Lair commit `125f84be`.

| Piece | Lair file:line | Here |
|---|---|---|
| `CHECKPOINT_KEEP_REQUESTS` | `src/logic/write-undo.ts:4` | `pub fn checkpoint_keep_requests() -> i64` |
| `undoSources` | `src/logic/write-undo.ts:7` | `pub fn undo_sources(...) -> Vec<i64>` (op indices) + `fn undo_start`, `fn touched` |
| `RELEASED_HOLD_MS` | `src/backend/delegation-retention.ts:13` | `pub fn released_hold_ms() -> i64` |
| `releasedCheckpointAttempt` | `src/backend/delegation-retention.ts:19` | `pub fn released_checkpoint_attempt(...) -> bool` + `fn ended`, `fn past`, `fn write_settled`, `fn released` |
| `referencedCheckpoints` | `src/backend/delegation-retention.ts:33` | `pub fn referenced_checkpoints(...) -> Vec<String>` + `fn undo_keeps`, `fn push_id` |

`Date.parse` is the lib `ms_from_iso` (`mod isotime;`, `bench/l3/lib`, R-6k-1). Not ported: `PLACES_FOLDER`,
`placesRoot`, `placeDir` (node:path, the host's) and the `now = Date.now()` default (the host passes `now`).

Files: `hand/ckptkeep.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases +
perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

Records are per-field arguments; strings become codes:

- status (item, attempt, other attempts): running 0, completed 1, failed 2, timeout 3, stopped 4, interrupted 5,
  unknown 6, preparing 7, any other 8, absent / "" -1.
- op stage: preparing 0, writing 1, done 2, partial 3, failed 4, interrupted 5, other 6. op kind: apply 0, undo 1.
- file result: pending 0, written 1, deleted 2, skipped 3, failed 4; `file_merged` 0/1. Files are one flat list per
  write cut by cumulative ends `file_end` (op i owns `file_end[i-1]..file_end[i]`).
- outcome kind: absent -1, applied 0, discarded 1, other 2. place-removed reason: 1 `no-changes`, 0 other / absent.
  `files_len`: -1 when `files` is absent.
- `place`, `pid`, `resultUnknown`, `filesError`, `blocked`: the host's truthiness (pid 0 / NaN is false).
- Stamps in lists: "" is absent (`undefined` and "" are both falsy in TS). In `released_checkpoint_attempt` they are
  `Option<String>`.

`referenced_checkpoints` returns the ids in TS push order with empty ones dropped (`filter(Boolean)`).

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `Date.parse` takes non-ISO stamps (`2025-12-05T10:00Z`, RFC 2822, a space for `T`, …) | only the ISO forms of R-6k-1; any other text is not a time (`past` false). Spec judge: `spec.ts` = the judged lines with `Date.parse(` → `isoParse(` | accident (Lair writes `toISOString()` stamps only) |
| — | `attempts.some(...)` and the ops check run again for every candidate in `referencedCheckpoints` | `write_settled` computed once per call | intent kept, O(A²) repeat dropped; same output |
| — | `new Set(undoSources(write).filter(...).map(op => op.attemptId)).has(id)` | a scan over the undo sources for that id (no Set) | intent; same output |
| — | `!item.status` beside `ended(item.status)` | kept as written (redundant, `ended` already fails on absent) | accident, harmless; the `< -1` mutant of it is equivalent |

Every case where `lair.ts` and `spec.ts` differ must have a KD-1 stamp (run.py asserts it); the port is compared with
the spec there.

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/ckptkeep/run.py                 # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 125f84be)
PRUVC_RS=<pruvc> python3 bench/l3/ckptkeep/run.py --only cases    # or mutants / perf
python3 bench/l3/ckptkeep/run.py --random 4000                    # random records per entry (default 20000)
python3 bench/l3/ckptkeep/run.py --lair-copy DIR                  # DIR/src/{logic/write-undo.ts,backend/delegation-retention.ts} at 125f84be
```

On the PC Linux lane use `work/gate/linuxrun.sh` with `--lair-copy` (no Lair repo there; exit 90–93 = no lane, run on
the Mac). run.py asserts each TS block occurs exactly once at 125f84be, writes `work/lair/lair.ts` and `spec.ts`, builds
rs/rust and rs/llvm, and compares every case line of hand and Pruv against the judge. The judge pins `Date.now` to the
case's `now` (`referencedCheckpoints` calls `releasedCheckpointAttempt` with the default).

## Results (2026-12-05, Mac)

- Cases: 62155 (`K1 H1 R20096 F22057 U20000`), 0 unexplained differences on rs/rust and rs/llvm; KD-1 judged by spec:
  66 (R44, F22).
- Mutants: 16/16 killed (10 by the verifier, 6 by cases).
- Structure: the same 5 pub fns in the same order as hand, the same private helpers, loops and branch order.
- Perf: smoke, loaded (load average ~20–29); see the LMAP-DI notes. Only the rs/rust `released` M cell went ≥1.5x
  (2.05x) and did not hold on re-runs (0.71x–2.2x, bimodal); every other cell <1.5x.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | released 10000 | 0.912 (0.910-0.947) | at or under hand |
| rs/rust | referenced 10000 | 1.039 (1.019-1.105) | over hand in every run |
| rs/rust | released 1000000 | 0.943 (0.921-0.989) | at or under hand |
| rs/rust | referenced 1000000 | 1.068 (1.054-1.150) | over hand in every run |
| rs/llvm | released 10000 | 0.852 (0.833-0.989) | at or under hand |
| rs/llvm | referenced 10000 | 1.041 (1.011-1.178) | over hand in every run |
| rs/llvm | released 1000000 | 0.878 (0.875-0.897) | at or under hand |
| rs/llvm | referenced 1000000 | 1.052 (1.010-1.063) | over hand in every run |
