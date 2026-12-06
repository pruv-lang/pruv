# LMAP-HJ: delegation card status and delivery state

Source: `src/renderer/delegation.ts` and `src/renderer/state.ts` at Lair commit `6e7cbdaa`. `judge.mjs` asserts the
lines below one by one against that source, strips the type annotations and runs the function bodies in Node.
`resultText` and the formatters are stubs that return the key and the parameters to compare. The renderer module is
not loaded.

| Source and lines | Port and result |
| --- | --- |
| `longSec` 38, `warnSec` 39-43 | `long_ms`, `warn_ms`. The command warning is 180,000 ms. The "never" sentinel is 17,280,000,000,000,001 ms, above the largest elapsed time |
| `endedLabel` 47-51, `applyWaiting` 53 | `ended_code`. 1-6 equal the ended status code, 7 partial, 8 blocked, 9 unstructured, 10 empty, 11 applyWaiting |
| `splitTag` 71-74 | `split_tag_range`. Match: (name end, tag start); no match: (input length, -1). UTF-8 byte offsets |
| `firstLine` 96-98 | `first_line_range`. Byte range [first, last) of the first line that is not empty after trimming; (0, 0) if none |
| `deadlineText` 104-107, `runningText` 109-111 | `deadline_code`: none / soon / passed 0/1/2. `running_code`: running / warning / long 0/1/2 |
| `stateText` 114-120 | Running: `running_code`. Ended: label code, elapsed ms (-1 means omitted) and exit-code flag from `state_parts` |
| `correctionPending` 123, `waitReason` 127-131, `active` (`state.ts` 772-774) | `correction_pending`, `wait_reason`, `active`. Wait results: 9 waitMain, 10 waitGroup |
| `deliveryText` 133-149, `steerStateText` 1069-1070 | `delivery_code`, `steer_state_code`. 0 empty, 1 interrupted, 2 correctionPending, 3 held, 4 queued, 5 sending, 6 accepted, 7 unknown, 8 sendingTurn, 9 waitMain, 10 waitGroup, 11 cancelled. A lone steerDelivered is 12, and 0 on the card |
| `usageText` 154-160, `usageTitle` 163-171 | `usage_code`: 0 plain with the total input (cache unknown or above input), 1 cached (fresh and cached), 2 plain with the fresh input (cache count 0 or below). `usage_title_code`: noSplit / inputUnknownCache / split 0/1/2. `usage_fresh` is max(0, input - cached) |

## Inputs

The host interns string ids as i64 equality codes. Delegation status is 0-6 in the order
running / completed / failed / timeout / stopped / interrupted / unknown; outcome is -1 for none, then
done / partial / blocked / empty / unstructured 0-4. Turn status is 0-6 in the order
running / waiting-approval / stopping / completed / failed / interrupted / unknown; steer status is 0-3 for
delivered / sending / accepted / unknown. A correction field counts as present even when it is an empty string; an
empty delivered-turn id is normalised to absent. An empty or unparsable completion time is passed as known=false.
The host computes the command long-delay seconds and the worker's absolute warning time. Absolute times are within
±8,640,000,000,000,000 ms and token counts within ±10^15.

Parallel slices must have matching lengths. In the flattened queue and steer id slices each end offset closes the
half-open range that starts at the previous entry's end; an empty entry repeats the end offset. Only the range of
each offset is a `forall requires` (the search proofs need nothing else). Monotonicity, the last offset matching the
id count, per-element status ranges and id uniqueness are not in the contracts: the host builds the offsets.
Duplicate ids follow the source: first turn, first queue entry, last steer. The port copies no array or string.

`space_len` in both implementations is copied unchanged from `../echoredact/root.pruv` and
`../echoredact/hand/echoredact.rs`. Its byte branches are the JS `\s` / `trim()` set: U+0009-000D, U+0020, U+00A0,
U+1680, U+2000-200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF. The cases cover all of them and non-spaces such
as U+0085, U+180E, U+200B and U+2060. Line terminators that the regex dot rejects may appear inside the tag and in
the space before it, and are rejected in the name part.

## Run

From the repository root. `--lair-copy PATH` is a source tree holding the two pinned files at their original
relative paths; without it they are read with `git show` from `LAIR_REPO` or the default Lair checkout. `PRUVC_RS`
points at an existing compiler binary.

```sh
python3 -B bench/l3/delegcard/run.py --only cases --hand-only
python3 -B bench/l3/delegcard/run.py --only cases --lair-copy /path/to/lair
python3 -B bench/l3/delegcard/run.py --only mutants --lair-copy /path/to/lair
python3 -B bench/l3/delegcard/run.py --only perf --rounds 9
```

Without `--only`, all three steps run. A mutant must be rejected by the verifier or differ from the Node judge on the
Rust back end. Perf L calls the entry 100 times per round on input that walks 10,000 turns, queue entries, steers,
delegations and turn delivery ids to the end. Perf M calls the tag entry 100,000 times over four kinds of input.
Hand / Pruv order alternates per round; the report is the median time, the Pruv / hand ratio and the median number
of allocation and reallocation calls.

## Known differences and compiler gaps

- **KD-1**. For large time differences Lair subtracts as JS `Number` and converts to seconds, which can lose
  millisecond precision; the port keeps integer ms. Only when the absolute difference is at least 2^50 ms and the
  pinned source really differs from the BigInt spec result does the judge count KD-1 and require the BigInt result.
  Label and exit-code flag are still judged against the source.
- No cell is blocked on rs/rust or rs/llvm. Because of LMAPGS-E1 (GAPS.md), no `ensures` calls a loop fn. Calling
  `ended_code` would also carry its preconditions, so the `state_parts` contract spells out the label branches.

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 19.2-21.9 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | delivery_code L | 0.836 (0.826-0.854) | at or under hand |
| rs/rust | split_tag_range M | 0.828 (0.811-0.842) | at or under hand |
| rs/llvm | delivery_code L | 0.916 (0.892-0.927) | at or under hand |
| rs/llvm | split_tag_range M | 1.067 (1.041-1.077) | over hand in every run |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 13.8-17.0 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | delivery_code L | 0.833 (0.824-0.856) | at or under hand |
| rs/rust | split_tag_range M | 0.835 (0.831-0.865) | at or under hand |
| rs/llvm | delivery_code L | 0.934 (0.906-0.955) | at or under hand |
| rs/llvm | split_tag_range M | 1.064 (1.007-1.734) | over hand in every run |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.1-1.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | delivery_code L | 0.839 (0.834-0.842) | at or under hand |
| rs/rust | split_tag_range M | 0.853 (0.831-0.856) | at or under hand |
| rs/llvm | delivery_code L | 0.917 (0.915-0.923) | at or under hand |
| rs/llvm | split_tag_range M | 1.039 (0.999-1.119) | noise band (over median) |
