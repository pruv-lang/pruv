# LMAP-FX: context cap verdicts

The pure verdicts of Lair `src/backend/context-cap.ts` and `src/shared/context-limits.ts`, ported from Lair commit `5d1a968f`. The Pruv baseline is `c5984208` (e63). `hand/ctxcapjudge.rs` and `root.pruv` use the same branches, scan directions and borrowed inputs.

| Entry | Result |
| --- | --- |
| `context_cap_tokens`, `auto_compact_default` | 250000, 150000 |
| `legacy_percent_0`, `legacy_tokens_0`, `legacy_percent_1`, `legacy_tokens_1` | 50↔150000, 70↔250000 |
| `effective` | the default when nothing is stored; a stored 0 means off (-1) |
| `to_phone`, `from_phone` | legacy percent conversion; unset is -1, an unlisted value maps to the first row |
| `of_request` | a token request returns its value, a percent request is converted through the legacy table; null is -1 |
| `context_level` | 0 ok, 1 at or over the compaction threshold, 2 at or over the cap; the cap wins |
| `last_exec` | last index with execution info, else -1 |
| `last_max` | last index in the same slot with execution info and a numeric max, else -1 |
| `compacted_already` | true if, in the same thread, the last non-summary record is after the given request or is a failed auto compaction |
| `at_cap` | eligibility for a restart at the cap |
| `after_compaction` | whether, after an auto compaction completed or failed, cap restart eligibility should be evaluated |
| `cap_fast_reject` | true when the cap is known not to be reached without a full re-measurement |
| `cap_full` | true when the host measurement exists and is at or over the cap |
| `drain_code` | 1 if the start succeeded and the run is already inactive, else 0 |

## Host contract and differences

The host projects records into columns in the same order and reads a numeric flag of 0 as false. JS numbers are assumed to be integer token counts that can be passed exactly, and absence is passed as a separate flag. Strings are compared as raw UTF-8. The host passes valid string IDs.

For `contextReading`, the host calls `restartLengthOf` using the last execution index. If there are tokens, it takes the last max index from the columns filled for that execution's slot and reads the max itself. With no tokens or no max, the host returns null. When `cap_fast_reject` is false, the host judges the `restartLengthOf` measurement with `cap_full`. The restarting set, `begin`, `drain`, `live`, `isActive`, error handling, logging and dependency callbacks stay in the host. When `after_compaction` is true, the host goes on to evaluate `at_cap`. `restartLengthOf` is not ported here.

**KD-1**. Lair's record input cannot have parallel columns of different lengths. The port's host contract defines that on a length mismatch `last_max` returns -1, and `compacted_already` and `cap_fast_reject` return false. The judge checks this contract separately.

## Running

The heavy run happens on the PC, which has no Lair repository. Extract the two pinned files into `lair-copy/` (untracked, never commit it), run, then remove it:

```sh
for f in src/backend/context-cap.ts src/shared/context-limits.ts; do
  mkdir -p "bench/l3/ctxcapjudge/lair-copy/$(dirname "$f")"
  git -C /Users/spica4345/Projects/lair show "5d1a968f:$f" > "bench/l3/ctxcapjudge/lair-copy/$f"
done
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/ctxcapjudge/run.py --lair-copy bench/l3/ctxcapjudge/lair-copy'
rm -rf bench/l3/ctxcapjudge/lair-copy
```

The judge (Node 26) compares the pinned source text with the copy line by line, strips types and module declarations, and runs the Lair functions directly with fake measurements and dependencies. Boundary values and seeded random cases are fed identically to the hand-written Rust and to rs/rust and rs/llvm.

`--only cases|mutants|perf` limits the run. The mutant step verifies the original first, then catches each mutant by proof rejection or verdict mismatch. The perf smoke scans 100,000 compaction records and 10,000 cap records to the end and calls the context level verdict 1,000,000 times. For each backend it alternates the order of hand-written Rust and Pruv runs and prints median ns and the ratio. Performance is not a pass condition; formal measurement belongs to REMEAS-n.

## Results

PC Linux, 2026-12-05.

- Cases: 10,516 (seed 1) against the pinned Lair source. Hand-written Rust and Pruv pass all of them on rs/rust and rs/llvm, with 0 unexplained differences.
- Mutants: 7/7 killed on both backends, all by proof rejection.
- Perf smoke (median of 7 rounds, Pruv / hand; smoke only, owed to REMEAS-n):

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `compacted_already`, 100,000 | 1.169 (317048 → 370707 ns) | 1.460 (298476 → 435683 ns) |
| `cap_fast_reject`, 10,000 | 1.135 (28579 → 32423 ns) | 1.410 (24327 → 34309 ns) |
| `context_level`, 1,000,000 | 0.999 (902678 → 901760 ns) | 1.039 (761001 → 790897 ns) |

No cell reaches 1.5x. The cells above 1.0x were not root-caused.

## Gap rows applied

- LMAPAL-G2: constants are exposed as functions.
- LMAPAM-P1: records with string fields are projected into parallel columns.
- LMAPFA-G1: `Vec<String>` elements are passed directly to `string_eq`.
- LMAPEU-J1: the hand-written and Pruv implementations are each checked against the Lair verdicts.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.6-1.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | compacted_already n=100000 | 0.994 (0.977-1.016) | noise band (under median) |
| rs/rust | cap_fast_reject n=10000 | 0.960 (0.944-1.051) | noise band (under median) |
| rs/rust | context_level n=1000000 | 1.005 (0.986-1.023) | noise band (over median) |
| rs/llvm | compacted_already n=100000 | 0.976 (0.824-1.143) | noise band (under median) |
| rs/llvm | cap_fast_reject n=10000 | 0.922 (0.864-1.016) | noise band (under median) |
| rs/llvm | context_level n=1000000 | 1.020 (1.002-1.030) | over hand in every run |
