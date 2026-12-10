# LMAP-BK / LMAP-AAW: engine failure kinds (Lair @ dc75b4738)

The failure classifiers of three engines: Grok (`failureOf`, `causeOf`, plus `clip`, `lines`, `plainTitle`,
`activityKind`), agy (`failureOf`, `causeOf`, the `MODEL` / `NOT_SIGNED_IN` / `LOST_CONVERSATION` patterns,
`parseVersion`, `older`, `parseModels`, `agyModelsVerdict`) and Claude (`failureKind`, `failureCause`). Hand Rust first
(`hand/failkind.rs`), Pruv with the same types and fns in the same order (`root.pruv`), contracts pin the real values.
Node runs the Lair lines as the judge.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/grok-acp.ts` `clip` | 65-67 | `clip_cut`, `utf16_len`, `clip -> Clip` |
| same file, `lines` | 71-72 | `lines` |
| same file, `plainTitle` | 74-77 | `hook_cut`, `plain_title(Option<String>) -> Option<String>` |
| same file, `failureOf`, `causeOf` | 88-94, 96-99 | `unauthorized`, `timed_out`, `code_5xx`, the word lists, `grok_failure_of -> FailureKind`, `grok_cause_of -> Option<FailureCause>` |
| same file, `activityKind` | 124-136 | `starts`, `is_text`, `text_starts`, `activity_kind -> Activity` |
| `src/backend/agy-engine.ts` `MODEL`, `NOT_SIGNED_IN`, `LOST_CONVERSATION` | 25, 27, 29 | `model_ok`, `not_signed_in`, `lost_word`, `lost_within`, `keyword_len`, `lost_conversation` (each pattern is a fn) |
| same file, `failureOf`, `causeOf` | 34-43 | `gap_ci`, `agy_failure_of`, `agy_cause_of` |
| same file, `parseVersion`, `older` | 55-64 | `digits_end`, `digits_value`, `parse_version -> Option<Version>`, `older` |
| same file, `parseModels` | 66-76 | `listed` (the id Set as Vec + linear find, LMAPBB-G1), `parse_models -> Vec<EngineModel>` |
| same file, `agyModelsVerdict` | 78-83 | `agy_models_verdict(Option<i64>, ..) -> ModelsVerdict` (`Ready` carries the models) |
| `src/backend/claude-cli.ts` `failureKind`, `failureCause` | 194-204, 206-209 | `hit_your_limit`, `api_5xx`, `claude_failure_kind`, `claude_failure_cause` |

Types: `FailureKind` / `FailureCause` (`src/shared/turn-parts.ts`), `ActivityKind` / `ToolAction` / `Activity`
(`src/shared/session-run.ts`), `EngineModel` (`src/shared/engine-model.ts`), `Clip`, `Version`, `ModelsVerdict`. Bytes
are `u8`, positions and counts `usize`. The number codes of the enums live only in `harness.rs` and `judge.mjs`.
The one param that differs from hand Rust: `clip` takes `limit: i64`, not `usize` (GAPS LMAPPLAN174-G1).

Not ported (brief): `runGrokAcp`, `runAgyCommand`, `createAgyEngine`, `claudeArgs`, `readContextUsage`, `diffStatOf`,
`proposedChange`, codex `failureKind`. The judge loads 88 source lines in 15 ranges, each asserted by number and sha256,
plus one export line per file; `failureOf` / `causeOf` exist twice, so each file is its own module.

## Run

```
python3 bench/l3/failkind/run.py --only cases      # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/failkind/run.py --only mutants    # root.pruv mutants on rs/rust
python3 bench/l3/failkind/run.py --only structure  # types, fn order, loops / ifs / matches / calls per fn vs hand
python3 bench/l3/failkind/run.py --only perf       # M / L cells vs hand, time and memory
```

`cases` needs Node 26 and the Lair checkout (`LAIR_REPO`, default `~/Projects/lair`), or `--lair-copy DIR` holding the
three `src/backend/` files at that commit. Outputs go to `work/` (ignored).
Case tags (harness.rs `case`, judge.mjs `one`): `CL LN PT GF GC AK MO NS LC AF AC PV OL PM MS CK CC`. Texts over 64 bytes
compare as `#<bytes>:<FNV-1a 32>`.

The structure check leaves one thing out of the `if` count: Pruv's `if is_char_boundary(..)` guard before a `subview`
(the hand slice panics there instead).

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `.trim()` and `\s` also match Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port uses ASCII white space only (`plainTitle`, the 5 trims in `parseModels`). Engine output and model ids are ASCII-framed. | spec.mts (ASCII `\s` and trim) |
| KD-2 | bug (Lair) | `clip` slices UTF-16 units and can keep a lone high surrogate at the cut; the port drops it (one unit shorter). | spec.mts (drop the half) |
| KD-3 | intent | `Number(d)` of a digit run past 2^53 rounds; the port saturates at 2^53-1 (u64, SAFE_INT). The judge prints both with BigInt. | spec.mts (saturate) |

`older` takes `u64` parts (`parseVersion` gives no negative number), so no case holds a negative part.

## Results (2026-12-10, Mac, LMAP-AAW)

- Source: 88 lines in 15 ranges match dc75b4738 by number and sha256; 8 KD places by line, column and fragment sha256.
- Cases: 23560 (2828 fixed; pins, big texts, 6000 random, seed 1). rs/rust: **0 unexplained differences**; rs/llvm: **0
  unexplained differences**. KD judged by spec: 505 (KD-1 469, KD-2 29, KD-3 7).
- Mutants (rs/rust): 28 of 28 killed: 22 detected by cases, 6 rejected by the verifier.
- Structure: 9 types and 54 fns, diff 0.

## Perf smoke (2026-12-10, PC Linux WSL, main e8df9b83 + LMAP-AAW)

One run of 15 alternating rounds, median time, ratio = Pruv / hand. Smoke only, not a counted measurement.
Allocations and peak heap are equal to hand in every cell; max RSS is equal within 4 KB.

| cell | rs/rust | rs/llvm | allocs, peak heap B (both sides) |
|---|---|---|---|
| grokfail 200 | 0.967 | 0.757 | 0, 0 |
| agyfail 200 | 1.117 | 0.809 | 0, 0 |
| claude 200 | 1.180 | 0.505 | 0, 0 |
| title 200 | 1.036 | 1.106 | 1, 200 |
| models 2048/10 | 1.018 | 0.931 | 42, 5172 |
| grokfail 1048576 | 1.035 | 0.701 | 0, 0 |
| agyfail 1048576 | 0.964 | 0.726 | 0, 0 |
| claude 1048576 | 1.170 | 0.507 | 0, 0 |
| title 1048576 | 0.887 | 1.076 | 1, 1048576 |
| models 1048576/10000 | 0.913 | 1.096 | 34314, 3321552 |

Nine cells are over 1.0x (rows LMAPAAW-P1..P9); none is over 1.5x.

## Earlier results (2026-12-04, Mac, Lair a82308fe, flat entries)

- Source: 88 lines in 15 pieces match a82308fe by number, first line and hash.
- Cases: 20732 (pins, big texts, 6000 random, seed 1). rs/rust: **0 unexplained differences**; rs/llvm: **0
  unexplained differences**. KD judged by spec: 500 (KD-1 469, KD-2 27, KD-3 4).
- Mutants (rs/rust): 25 of 25 killed: 18 detected by cases, 4 rejected by `ensures`, 3 by `invariant_preserved`.
  Two first-draft mutants were equivalent (`v <= m` under `v != m`; dropping the `\r$` strip, which every later trim
  covers) and were replaced.
- Structure: 61 fns in root.pruv, 61 in hand, same names in the same order. Diff 0.

### Perf (Mac only, PC re-measure pending; 9 rounds, median; ratio = Pruv / hand)

The PC Linux lane is off by user decision (`linuxrun.sh` exit 90, `work/gate/LINUX_OFF`), so these cells are Mac
figures, not gate figures. The harness alternates hand and Pruv rounds per lane (`pair`), so drift hits both. Mac load
average was 64-85 during the run.

| lane | cell | rs/rust | rs/llvm | allocs (pruv / hand) |
|---|---|---|---|---|
| grokfail (`failureOf` + `causeOf`) | M 200 B | 0.913 | 0.733 | 0 / 0 |
| agyfail (`failureOf` + `causeOf` + `LOST_CONVERSATION`) | M 200 B | 0.923 | 0.726 | 0 / 0 |
| claude (`failureKind` + `failureCause`) | M 200 B | 0.885 | 0.700 | 0 / 0 |
| title (`plainTitle` + `lines`) | M 200 B | 1.000 | 1.336 | 1 / 1 |
| models (`parseModels` + verdict) | M 2 KB / 10 lines | **1.143** | 0.848 | 48 / 48 |
| grokfail | L 1 MB | **1.089** | 0.709 | 0 / 0 |
| agyfail | L 1 MB | 1.032 | 0.708 | 0 / 0 |
| claude | L 1 MB | **1.054** | 0.575 | 0 / 0 |
| title | L 1 MB | 0.793 | 0.581 | 1 / 1 |
| models | L 1 MB / 10,000 lines | 0.912 | 1.033 | 34340 / 34340 |

- models M rs/rust 1.143 > 1.05: the per-model `vec_push(move out, ...)` (LMAPAY-P1, VEC-PUSH-1). No workaround.
- grokfail L 1.089 and claude L 1.054 on rs/rust only, equal allocations, under a loaded Mac; the PC re-measure decides.
- title M rs/llvm is 125 vs 167 ns, the timer grain.
- An earlier run that timed all hand rounds and then all Pruv rounds showed title L 2.0-3.4 and grokfail L 1.2-1.8;
  alternating rounds removed that, so no new perf row is opened.

## Gaps cited

LMAPPLAN174-G1 (`clip` limit stays `i64`), LMAPBB-G1 (Set as Vec + linear find), LMAPAY-P1 / VEC-PUSH-1 (models),
and the smoke rows LMAPAAW-P1..P9 in `work/lgapplan/GAPS.md`.

## Earlier perf (PC Linux, REMEAS-2, K=5, flat entries)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replaced the earlier Mac numbers of that port.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | grokfail 200 | 0.973 (0.965-0.980) | at or under hand |
| rs/rust | agyfail 200 | 0.978 (0.885-0.999) | at or under hand |
| rs/rust | claude 200 | 1.054 (1.016-1.135) | over hand in every run |
| rs/rust | title 200 | 0.965 (0.791-1.107) | noise band (under median) |
| rs/rust | models 2048/10 | 1.027 (1.023-1.051) | over hand in every run |
| rs/rust | grokfail 1048576 | 0.986 (0.957-1.004) | noise band (under median) |
| rs/rust | agyfail 1048576 | 1.027 (0.959-1.164) | noise band (over median) |
| rs/rust | claude 1048576 | 1.142 (1.133-1.261) | over hand in every run |
| rs/rust | title 1048576 | 0.937 (0.907-0.968) | at or under hand |
| rs/rust | models 1048576/10000 | 1.098 (0.966-1.149) | noise band (over median) |
| rs/llvm | grokfail 200 | 0.670 (0.650-0.687) | at or under hand |
| rs/llvm | agyfail 200 | 0.788 (0.723-0.804) | at or under hand |
| rs/llvm | claude 200 | 0.623 (0.612-0.662) | at or under hand |
| rs/llvm | title 200 | 1.004 (0.873-1.143) | noise band (over median) |
| rs/llvm | models 2048/10 | 0.846 (0.832-0.907) | at or under hand |
| rs/llvm | grokfail 1048576 | 0.663 (0.653-0.668) | at or under hand |
| rs/llvm | agyfail 1048576 | 0.741 (0.706-0.753) | at or under hand |
| rs/llvm | claude 1048576 | 0.564 (0.553-0.596) | at or under hand |
| rs/llvm | title 1048576 | 1.033 (1.001-1.048) | over hand in every run |
| rs/llvm | models 1048576/10000 | 1.101 (1.061-1.131) | over hand in every run |
