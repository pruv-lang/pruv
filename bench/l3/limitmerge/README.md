# LMAP-HH: usage-limit window merge and state release

Port of the decision half of Lair `6e7cbdaa`: `src/backend/limits.ts` lines 176-225 and
`src/logic/limit-now.ts` lines 1-20. It covers merging usage-limit windows, removing request-only
windows, releasing the state after a query, live limit evidence, and Codex reset credits.
The port base is `71948fd1` (batch e65).

- The host unpacks records into parallel arrays and lowercases the scope text. A missing scope is "".
  The merged list is the first 12 incoming windows followed by the previous windows whose indexes
  `merge_keep` returns.
- `queried_state` looks for request-only windows in all previous windows and for any that remain in
  the merged list. Every previous window kept by a full query is request-only, so a non-empty index
  list is enough.
- State codes are `ready_code() == 0` and `usage_limit_code() == 1`; other codes pass through. With no
  limit record the host passes empty arrays. The host decides `usedPercent >= 100` and whether a reset
  time exists.
- Parallel arrays must have equal lengths. `now` is an integer millisecond value in the JS time range;
  minutes are an integer plus a presence flag. The reset-credit expiry result is the raw integer, and
  `0` means no candidate. Object reads, credit field replacement and `epoch` stay in the host.
- `evidence_alive` and the Pruv `JS_TIME_MAX` are copied from `bench/l3/isotime`. Pruv uses
  `mod isotime;` and `bench/l3/lib`; hand Rust carries the matching ISO parser and its helpers.
  `request_only_count`, `request_only_id` and the private `is_request_only` are copied on both sides
  from `bench/l3/aitargets`.

## Contracts

The merged length saturates at exactly 12. For the kept indexes the proofs give an upper bound on the
count, the range, increasing order, and a two-field mismatch against every incoming window. For a
partial update with no incoming windows the kept count is exact. The reset-credit expiry has a range, is
a lower bound of every usable candidate, and a positive result belongs to some candidate. No
per-element string-length `requires` is needed, so none is written (LMAPGH-P1, LMAPEZ-C1).

Some contracts are weak: `has_request_only` and `has_live_limit_evidence` have no `ensures`,
`without_request_only` does not pin completeness, and `queried_state` / `state_with_evidence` pin only
the possible result codes. A contract cannot call the copied private predicate (DX) or a loop function
(LGCF-E1, LMAPGS-E1). The full input-output relation of these entries is checked by oracle cases.

## Known differences

| Item | Rule and judge |
| --- | --- |
| KD-key | Inputs whose Lair colon-joined keys collide are decided by two-field equality. The real request-only id has no colon. |
| KD-spread | Lair's `Math.min(...expires)` over a huge array can throw `RangeError`. The one-pass minimum is checked with 200,000 candidates. |
| KD-date | Same ISO grammar as isotime KD-1. Rows where V8 accepts a legacy date string and answers differently are judged by the ISO spec. |
| Input range | As in isotime KD-2, minutes are integers only. Unicode lowercasing of the scope is done by the host. |

## Run

From the repository root. Needs Python 3, Node 22.13 or later, Rust and the LLVM link tools.
`RUSTC` and `CLANG` optionally override the tools. Output goes under `work/` in this folder.

```sh
python3 bench/l3/limitmerge/run.py                    # cases, mutants and perf
python3 bench/l3/limitmerge/run.py --only cases
python3 bench/l3/limitmerge/run.py --only mutants
python3 bench/l3/limitmerge/run.py --only perf --rounds 5
```

Without a Lair repository, pass `--lair-copy DIR` holding the two files above from the pinned commit at
their original relative paths. The Node judge compares the quoted source line by line before running.

Perf cells:

- M, `merge_keep`, 100,000 calls: 11 incoming and 12 previous windows, the first 11 matching on id and
  scope, partial update. The bundle plan said 12 + 12, but 12 incoming windows leave no room under the
  cap, so the compare loops would never run.
- L, `reset_credits_earliest`: one pass over 100,000 reset credits.

## Results

Smoke, PC Linux (2026-12-05, 5 rounds). Not a counted measurement; owed to a REMEAS run.

- Cases: 24,386 per back end, 0 unexplained differences on rs/rust and rs/llvm.
- Mutants: 4/4 killed on both back ends (3 rejected by the proof, 1 by 184 differing cases).
- Structure: 0 differences from hand Rust after normalization.

| Cell | rs/rust vs hand | rs/llvm vs hand |
| --- | --- | --- |
| M `merge_keep` | 0.984x | 1.268x |
| L `reset_credits_earliest` | 0.895x | 0.954x |

An earlier run on the same lane gave rs/llvm M 1.217x and L 1.220x (its rs/rust harness did not
compile, so it has no rs/rust numbers).

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.2-41.5 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M merge_keep | 1.128 (1.061-1.408) | over hand in every run |
| rs/rust | L reset_credits_earliest | 1.000 (0.954-1.046) | noise band (under median) |
| rs/llvm | M merge_keep | 1.332 (1.014-1.456) | over hand in every run |
| rs/llvm | L reset_credits_earliest | 1.207 (0.897-1.956) | noise band (over median) |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 1.2-28.9 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M merge_keep | 1.114 (1.092-1.266) | over hand in every run |
| rs/rust | L reset_credits_earliest | 0.997 (0.922-1.063) | noise band (under median) |
| rs/llvm | M merge_keep | 1.391 (1.340-1.955) | over hand in every run |
| rs/llvm | L reset_credits_earliest | 0.989 (0.850-1.147) | noise band (under median) |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 0.1-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M merge_keep | 1.066 (1.040-1.069) | over hand in every run |
| rs/rust | L reset_credits_earliest | 1.019 (0.956-1.222) | noise band (over median) |
| rs/llvm | M merge_keep | 1.356 (1.351-1.397) | over hand in every run |
| rs/llvm | L reset_credits_earliest | 1.025 (0.978-1.207) | noise band (over median) |
