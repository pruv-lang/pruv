# LMAP-BJ: delegation report frame: report constants, `clip`, `stripFence`, the frame of `parseReport`, `runEndOf`, `judgeRun` (Lair @ a82308fe)

The pure framing of a delegated worker's report in Lair:
- the report constants (`REPORT_MARKER`, `REPORT_VERSION`, `REPORT_END`, `REPORT_LIMITS`);
- `clip` and `stripFence`;
- the part of `parseReport` up to `JSON.parse`, which finds the run's last marker, the end marker, the candidate and the raw-limit check;
- `runEndOf`, which maps a delegation status to a run end;
- `judgeRun`, which gives the app's outcome code and whether the contract is met.

Hand Rust came first (`hand/reportframe.rs`). Pruv follows in the same structure (`root.pruv`), with contracts that pin the boundaries. The judge is Node running the Lair lines themselves.

## Pieces (Lair commit a82308fe)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/delegation-types.ts` `REPORT_MARKER`, `REPORT_VERSION`, `REPORT_END` | 402-405 | `report_marker`, `report_version`, `report_end` (constants as fns, LMAPAL-G2) |
| same file, `REPORT_LIMITS` | 407-408 | one fn per field: `report_limit_block` 4000, `_raw` 16000, `_summary` 600, `_missing_items` 10, `_missing_chars` 300, `_evidence_items` 10, `_evidence_chars` 200 |
| `src/backend/delegation/contract.ts` `REPORT_OUTCOMES` | 13 | `report_outcome_code`: the index in `['done', 'partial', 'blocked']`, or -1 when `!includes` |
| `clip` | 134-136 | `units` (UTF-16 length), `clip_end`, and the per-field entries `clip_text` / `clip_cut` (LMAPAH-G1) |
| `stripFence` | 138-148 | `is_ws`, `trim_lo`, `trim_hi`, `fence_at`, `first_byte`, `strip_fence` |
| `parseReport`, the frame up to `JSON.parse` | 151-163 | `last_index_of`, `index_of`, `marker_of`, a private `Frame` of byte offsets with `report_frame`, and per-field entries: `report_frame_state` (parse 0 / unstructured 1 / empty 2), `report_frame_body` (`whole`), `report_frame_json` (`stripFence(candidate)`, the text `JSON.parse` reads), `report_frame_before`, `report_frame_tail`, `report_frame_kept` (`` `${before}${tail}`.trim() ``, the structured body, line 237) |
| `runEndOf` | 241-252 | `run_end_of`. Status: running 0, completed 1, failed 2, timeout 3, stopped 4, interrupted 5, unknown 6. End: ok 0, failed 1, timeout 2, stopped 3, interrupted 4, unknown 5. |
| `judgeRun` | 254-264 | private `judge_run` and the entries `judge_run_outcome` / `judge_run_contract_met`. Outcome: none 0, done 1, partial 2, blocked 3, empty 4, unstructured 5. |

Inputs to `judgeRun`:
- `report_state`: structured 0, unstructured 1, empty 2, legacy 3.
- `has_report`: whether `parsed.report` is present.
- `reported_outcome`: done 0, partial 1, blocked 2. It is read only when there is a report; the host passes 0 otherwise.
- `missing_count`: `report.missing.length`.

`contractMet` is set only in the structured branch, to `outcome === 'done'`.

Not ported, per the brief: `parseContractInput`, `newRunId`, `workerTask`, `carryReport`, `reportLines`, the i18n text fns, and everything in `parseReport` after `JSON.parse`. That includes the outcome check on the parsed object and the field clipping.

The judge runs 139 lines in 5 ranges, each asserted once against the files at a82308fe by line number, first line and hash. A glue tail follows:
- `reportFrame`, which is `parseReport`'s own lines from `const whole` to the raw-limit return (copied from the asserted text, not retyped), closed by a return of the parse fields;
- an export line for the private `clip`, `stripFence` and `REPORT_OUTCOMES`.

Every frame case also runs the whole `parseReport` and asserts that the frame agrees with it:
- the state and the body;
- on parse, the body is `kept` when the JSON is accepted and `whole` when it is not.

So the glue cannot drift from the source.

Port notes:
- Bytes and units: text is UTF-8 `str`, searched as bytes. The markers, `REPORT_END` and the fence are ASCII, so `lastIndexOf` and `indexOf` split the text where the UTF-16 search splits it. Only the limits count UTF-16 units: `units` counts 2 for a 4-byte lead byte, 1 for any other lead byte and 0 for a continuation byte.
- `clip_end` gives the longest prefix of at most `max` units that ends on a char boundary. A pair cut at the limit is left out whole (KD-2).
- `report_frame_kept` reads `trim(before ++ tail)` in place. If `before` is all white space, the result is the trimmed tail. If the tail is all white space, the result is the trimmed `before`. Otherwise it is `before` from its first non-white byte, followed by `tail` up to its last non-white byte (one allocation).
- In `marker_of`, the marker `<<<LAIR_REPORT v1 {runId}>>>` is `len(runId) + 21` bytes. A run id over 2^30 bytes returns the no-marker frame (the 2^40 push bound; never hit). Hand has the same check.

## Run

```
python3 bench/l3/reportframe/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/reportframe/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/reportframe/run.py --only perf --rounds 11   # M and L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show a82308fe:...`), or `--lair-copy DIR` holding the two `src/` files at that commit. Outputs go to `work/`, which is ignored. Every run also checks the structure: the fn names of root.pruv and hand, in file order.

Perf cells:
- frame: `report_frame_state` + `_json` + `_kept` per call. M is a 4 KB worker reply ×256. L is a 1 MB reply with the block near the end, ×1.
- over: a 16,001-unit candidate, `_state` + `_body`. M ×256, L ×16.
- judge: `judge_run_outcome` + `_contract_met`. M is 1 run ×4096. L is 10,000 runs ×1.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `trim()` (in `whole`, `stripFence` and the structured body) also strips Unicode white space (NBSP, U+3000, BOM, U+2028, U+0085, ...). The port strips ASCII 9..13 and 32 only. | spec.ts (every `.trim()` replaced by an ASCII `[\t\n\v\f\r ]` strip) |
| KD-2 | intent | `value.slice(0, max)` in `clip` may cut a surrogate pair and keep the lone high half. The port leaves the whole pair out. | spec.ts (`slice(0, max)` then a trailing high surrogate dropped) |

No bug or accident rows. A result holding a lone surrogate without a differing spec column would be tagged `LS`. None occurred.

## Results (2026-12-04)

- Source: 139 lines in 5 ranges match a82308fe, each asserted once.
- Cases (Mac): 4043 in total: P 2051, K 775, J 672, S 526, O 11, E 7, C 1. They are boundary pins plus 3000 random cases (seed 1).
  - The boundary pins include candidates of 15,999 / 16,000 / 16,001 units (ASCII, 3-byte, astral pairs, with and without END), several markers (the last one wins), END before the marker, other runs' markers, an empty run id, Unicode run ids, and the full J grid.
  - rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**.
  - KD judged by spec: 786 (KD-1 772: S 121 and P 651; KD-2 14).
- Mutants (rs/rust): 14 of 14 killed (see `run.py` MUTANTS). 6 were detected by the cases and 8 were rejected by `ensures` or `call_requires`.
- Structure: 35 fns in root.pruv and 35 in hand, with the same names in the same order. Diff 0.

### Perf (PC Linux lane; 11 rounds, median; ratio = Pruv / hand; allocs per round Pruv/hand)

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| frame (4 KB / 1 MB reply) | 0.939 (4352/1280) | 0.998 (17/5) | 0.793 (1280/1280) | 0.882 (5/5) |
| over (16,001-unit candidate) | 0.865 (2816/768) | 0.893 (176/48) | 0.778 (768/768) | 0.774 (48/48) |
| judge (1 run ×4096 / 10,000 runs) | **1.219** | **1.359** | **1.661** | 1.009 |

The frame and over cells are at or under hand on both back ends.

The judge cells are open. Each call costs about 1 ns: M is 3.1 / 4.2 µs for 4096 calls, and L is 9.4-15.7 µs for 10,000 runs. Hand has no entry checks. Each of the two pub entries checks its `requires 0 <= reported_outcome <= 2 && 0 <= missing_count` in i128 on every call, and that is the whole difference in the generated body (`work/rs_rust/root_gen.rs`). Cited: LMAPI-N2 / CE-F1..F3 (entry-check cost). rs/llvm L is at 1.009.

rs/rust allocates more than hand in the frame and over cells: 4 more per `report_frame` call. On rs/rust, `report_marker()`, `report_version()` and `report_end()` (`-> str` constant fns, LMAPAL-G2) each return a fresh `String`. rs/llvm allocations are equal to hand. Time is still under hand.

## Gaps

- LMAPAL-G2: the constants and `REPORT_LIMITS` as fns. On rs/rust each text constant call allocates (perf above).
- LMAPAH-G1: `clip`'s `{ text, cut }` and the frame's fields as per-field entries. Each frame entry re-runs the frame scan; perf measures three of them per call.
- LMAPAS-G1: not hit. There is no `Option<String>` param: `judgeRun`'s `parsed.report` is `has_report` plus the int fields.
- LMAPAY-P1: not hit (no `vec_push`). LMAPAU-P1: not hit (no `Vec<String>` param).
- LMAPI-N2 / CE-F1..F3: the judge cells (ratios above).

## Contracts

- Constants: exact lengths and values.
- `report_outcome_code`: -1..2. A length other than 4 or 7 gives -1. 0 implies length 4; 1 or 2 implies length 7.
- `units`: 0 ≤ result ≤ 2·bytes. All ASCII gives the byte count.
- `clip_end`, `clip_text`, `clip_cut`: never longer than the input. All ASCII gives exactly `min(len, max)`, and `cut` is `len > max`.
- `trim_lo` / `trim_hi`: everything skipped is white space, and the first or last byte kept is not. `first_byte`: the first match, or none in the range.
- `strip_fence`: no longer than the input. A non-empty result has non-white ends. All-white input gives `''`.
- `last_index_of` / `index_of`: a hit is in range and matches the needle byte for byte. A needle longer than the text gives -1.
- `marker_of`: `len(run_id) + 21` bytes.
- `report_frame`: state 0..2, and empty means `lo == hi`. The trimmed ends are non-white. On parse, `at + 21 + len(run_id) == cand_lo ≤ cand_hi ≤ tail_lo ≤ len`, and either the candidate runs to the end or `tail_lo == cand_hi + 21` (END). A text shorter than the marker never parses.
- Frame entries: body ends are non-white. `json`, `before`, `tail` and `kept` are `''` unless parse, and each fits beside the marker.
- `run_end_of`: 0..5. Statuses 1..5 map to status − 1; running and unknown map to 5.
- `judge_run`: one ensures per branch of `judgeRun`. `judge_run_contract_met` is exactly `end ok ∧ structured ∧ report ∧ done ∧ no missing`.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | frame cell=L | 0.997 (0.982-1.004) | noise band (under median) |
| rs/rust | judge cell=L | 1.723 (1.422-2.080) | over hand in every run |
| rs/rust | over cell=L | 0.775 (0.759-0.792) | at or under hand |
| rs/rust | frame cell=M | 0.783 (0.765-0.800) | at or under hand |
| rs/rust | judge cell=M | 1.220 (1.217-1.222) | over hand in every run |
| rs/rust | over cell=M | 0.770 (0.765-0.776) | at or under hand |
| rs/llvm | frame cell=L | 1.006 (0.999-1.019) | noise band (over median) |
| rs/llvm | judge cell=L | 0.985 (0.967-1.078) | noise band (under median) |
| rs/llvm | over cell=L | 0.764 (0.760-0.768) | at or under hand |
| rs/llvm | frame cell=M | 0.809 (0.789-0.829) | at or under hand |
| rs/llvm | judge cell=M | 1.664 (1.662-1.771) | over hand in every run |
| rs/llvm | over cell=M | 0.769 (0.757-0.786) | at or under hand |
