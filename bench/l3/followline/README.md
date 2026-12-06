# followline

Decision benchmark for Lair delegation lineage and refusal verdicts at
`85998d42`. The Node judge checks each extracted line against its pinned source
and evaluates the TypeScript function bodies with type annotations removed.
Only the selected bodies, constants and a wire-key adapter enter the oracle.
The runner stages the three source files inside this benchmark directory and
removes that copy after the run.

## Interface

Record arguments are parallel columns. The host supplies presence flags and
folds absent attempts to 1 and absent refusal counts to 0. It copies prior
follow-up metadata from the index returned by `retry_lineage` and derives the
origin of `next_attempt` from the prior record. It also owns fixed-field
checks, applicable-candidate calculation, preparation and rechecks, target
selection, refusal rendering and wire conversion. The judge obtains the
changed-candidate flag from the pinned `applicableCandidate` body.

| Field | Codes in ascending order |
| --- | --- |
| Mode | research, generate, command, write, check |
| Status | running, completed, failed, timeout, stopped, interrupted, unknown |
| Process | absent, alive, gone, unchecked |
| Outcome | absent, applied, discarded |
| Refusal | none, not-found, fixed, mode, superseded, busy, write-pending, chain-limit |
| Retry unknown refusal | none, unknownAlive, unknownUnchecked, unknownWorkerAlive, unknownWorkerUnchecked |

An index of -1 represents absence. A refusal-at result includes the last
visited index only for a superseded verdict. A missing retry lineage has
attempt 0. An empty release timestamp represents absence. Inputs are valid
UTF-8 strings, and numeric comparisons with the JS oracle use safe integers
within the arithmetic preconditions.

The hand code was written first. Both implementations scan the same UTF-8
bytes, borrow record origins and map lookup keys, copy keys at insertion,
and build outputs in place. Superseded detection uses two passes over the
lineages followed by a projection from ID membership to row flags. The
latest walk scans candidates in input order and tracks visited IDs. The
precomputed flag path accepts per-item inputs and skips lineage construction.

## Known differences

- **Whitespace.** Both ports trim ASCII whitespace (U+0009 through U+000D
  and U+0020). JavaScript also trims characters such as NBSP and BOM. The
  Node judge asserts the pinned JS outcome and independently checks the
  ASCII result on both missed and newly reachable IDs. The eight-unit
  rule still counts UTF-16 units, including two per supplementary scalar.
  Isolated surrogate code units fall outside the UTF-8 input domain.
- **Retained ordering and damaged-record behavior.** Exact lookup and retry
  lookup take the first exact row. Duplicate prefix rows are ambiguous.
  Duplicate IDs share superseded membership and share the visited bit.
  A cycle returns the last reachable row in list order. Missing retry
  origins are still lineage keys, and the superseded maximum starts at
  zero even for negative stored attempts. Boundary fixtures check these
  outcomes. A missing applied candidate falls back to the first candidate,
  and an empty list yields index -1. The input domain and these fixtures
  require no additional changes to the TS verdicts.

## Proof status and gaps

The root verifies on both back ends. The Rust back end builds it directly;
the LLVM lane goes through the generated Rust bindings. On e65 (main
`2d1db94c`), PC Linux: 4,949 cases with 0 differences for hand/Node,
rs/rust and rs/llvm, and all six mutants are killed (four by the verifier,
two by cases).

- LMAPGI-G1 (closed by LG-ELEMVIEW, R-6g9-23). `origin_of(ids, retry_of,
  has_retry, i) -> ref str from(ids, retry_of)` returns a view of the
  element (hand `fn origin_of<'a>(ids: &'a [String], retry_of: &'a [String],
  ..) -> &'a str`), so callers pass the columns and the index; no copy.
- LMAPDT-G2. Set membership facts do not persist across loops, so the walk
  in `latest_with_flags` cannot be proved to end from `seen` alone. Both
  ports bound it by `steps < len(ids)`. Each step visits a new ID, so the
  bound never changes a result.
- `superseded`, `latest` and `refusal_at` require at most 1,000,000,000
  records, which discharges the set capacity precondition.
- The superseded projection and the walk carry shape and range contracts
  only. Their decisions are covered by the judge. LMAPDO-V1 also limits
  facts about values read from the top map.
- LMAPFA-G1. Both ports use the same `owned_key` helper.
- LMAPDO-G1 / LMAPFU-P1. String keys are owned on insert and borrowed on
  lookup in both ports.
- LMAPGH-P1 / LMAPGE-P1. Vector-of-string element-length `forall requires`
  were left out. LGCFD3-F1. Entry requires contain no runtime `string_eq`.

Contracts pin scalar verdicts and constants, first exact matches, the retry
maximum and pair fields, candidate choice, refusal precedence, and
untrimmed resolution.

## Running

From the repository root, put Cargo on PATH and use the same compiler
discovery as `importsum`. On Linux build the repository compiler at
`pruvc-rs/target/release/pruvc` or set `PRUVC_RS`. Node and rustc are
required for judging, with clang needed for the LLVM lane.

```sh
python3 bench/l3/followline/run.py --only hand
python3 bench/l3/followline/run.py --only cases
python3 bench/l3/followline/run.py --only mutants
python3 bench/l3/followline/run.py --smoke --rounds 3
```

Use `--lair-copy DIR` with the three pinned files at their original
`src/` paths. The exact line checks still apply. Use `--seed` and
`--random` to vary random coverage. A backend that fails to build is
reported as a failed run.

The smoke cells alternate timing order per round and have no timing gate.
They cover superseded over 100,000 rows in 10,000 lineages, latest over a
2,000-row follow-up chain, and one million flag-only refusal calls.

Smoke, PC Linux (median of 3 rounds, Pruv / hand; not a gate):

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| superseded L | 1.17 | 1.28 |
| latest L | 0.91 | 0.55 |
| refusal flags M | 1.24 | 1.42 |

Cells with `Vec<String>` entry parameters or string-key inserts stay off
the gate (LMAPEK-P1 / LMAPEN-P1 / LMAPGF-P1, LMAPDO-G1 / LMAPFU-P1).

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | superseded L | 0.993 (0.990-0.997) | at or under hand |
| rs/rust | latest L | 1.017 (0.989-1.036) | noise band (over median) |
| rs/rust | refusal M | 1.121 (1.116-1.121) | over hand in every run |
| rs/llvm | superseded L | 1.569 (1.516-1.798) | over hand in every run |
| rs/llvm | latest L | 0.521 (0.508-0.531) | at or under hand |
| rs/llvm | refusal M | 1.438 (1.420-1.448) | over hand in every run |
