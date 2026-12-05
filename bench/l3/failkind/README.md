# LMAP-BK: engine failure kinds (Lair @ a82308fe)

The failure classifiers of three engines: Grok (`failureOf`, `causeOf`, plus `clip`, `lines`, `plainTitle`,
`activityKind`), agy (`failureOf`, `causeOf`, the `MODEL` / `NOT_SIGNED_IN` / `LOST_CONVERSATION` patterns,
`parseVersion`, `older`, `parseModels`, `agyModelsVerdict`) and Claude (`failureKind`, `failureCause`). Hand Rust first
(`hand/failkind.rs`), Pruv in the same structure (`root.pruv`), contracts pin the real values. Node runs the Lair lines
as the judge.

## Pieces (Lair commit a82308fe)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/grok-acp.ts` `clip` | 59-61 | `clip_cut`, `utf16_len`, `clip_truncated` / `clip_value` (one entry per field, LMAPAH-G1) |
| same file, `lines` | 65-66 | `lines` |
| same file, `plainTitle` | 68-71 | `hook_cut`, `plain_title_has` / `plain_title_text` (`string \| undefined` is a `(has, text)` pair, LMAPAS-G1; the result likewise, LG-11) |
| same file, `failureOf`, `causeOf` | 82-88, 90-93 | `unauthorized`, `timed_out`, `code_5xx`, the word lists, `grok_failure_of`, `grok_cause_of` |
| same file, `activityKind` | 118-130 | `starts`, `ActivityOf`, `activity`, `activity_kind` / `activity_action` |
| `src/backend/agy-engine.ts` `MODEL`, `NOT_SIGNED_IN`, `LOST_CONVERSATION` | 25, 27, 29 | `model_ok`, `not_signed_in`, `lost_word`, `lost_within`, `lost_conversation` (a `pub const` RegExp is not exported, LMAPAL-G2: each is a fn) |
| same file, `failureOf`, `causeOf` | 34-43 | `gap_ci`, `agy_failure_of`, `agy_cause_of` |
| same file, `parseVersion`, `older` | 55-64 | `Version`, `digits_end`, `digits_value`, `parse_version`, `version_has` / `_major` / `_minor` / `_patch`, `older` |
| same file, `parseModels` | 66-76 | `Models`, `listed` (the id Set as Vec + linear find, LMAPBB-G1), `parse_models`, `parse_models_ids` / `parse_models_labels` (no Vec-of-records result, LMAPAM-P1) |
| same file, `agyModelsVerdict` | 78-83 | `models_state` (`code: number \| null` is `(has_code, code)`) |
| `src/backend/claude-cli.ts` `failureKind`, `failureCause` | 194-204, 206-209 | `hit_your_limit`, `api_5xx`, `claude_failure_kind`, `claude_failure_cause` |

Codes: FailureKind usage-limit 0, context-window 1, retry-later 2, auth 3, other 6; cause none -1, overloaded 0;
activity kind reasoning 1 .. agent 8, action -1 / read 0 / search 1 / list 2; models state login-required 0, unknown 1,
ready 2.

Not ported (brief): `runGrokAcp`, `runAgyCommand`, `createAgyEngine`, `claudeArgs`, `readContextUsage`, `diffStatOf`,
`proposedChange`, codex `failureKind`. The judge loads the 88 source lines in 15 pieces, each asserted by number,
first line and sha256, plus one export line per file; `failureOf` / `causeOf` exist twice, so each file is its own
module.

## Run

```
python3 bench/l3/failkind/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/failkind/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/failkind/run.py --only perf      # M / L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show a82308fe:...`), or `--lair-copy DIR` holding the three
`src/backend/` files at that commit. Outputs go to `work/` (ignored). Every run checks the structure first.
Case tags (harness.rs `case`, judge.mjs `one`): `CL LN PT GF GC AK MO NS LC AF AC PV OL PM MS CK CC`. Texts over 64 bytes
compare as `#<bytes>:<FNV-1a 32>`.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `.trim()` and `\s` also match Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port uses ASCII white space only (`plainTitle`, the 5 trims in `parseModels`). Engine output and model ids are ASCII-framed. | spec.ts (ASCII `\s` and trim) |
| KD-2 | bug (Lair) | `clip` slices UTF-16 units and can keep a lone high surrogate at the cut; the port drops it (one unit shorter). | spec.ts (drop the half) |
| KD-3 | intent | `Number(d)` of a digit run past 2^53 rounds; the port saturates at 2^53-1 (i64, SAFE_INT). The judge prints both with BigInt. | spec.ts (saturate) |

## Results (2026-12-04, Mac)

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

LMAPAH-G1 (struct result, one entry per field), LMAPAL-G2 (`pub const` not exported), LMAPAM-P1 (no Vec-of-records),
LMAPAS-G1 (`Option<String>` param), LG-11 (`Option` / struct result), LG-16, LG-19/20/26, LMAPAR-G1/G2, LMAPBB-G1
(Set as Vec + linear find), LGLLVM6-V1, LMAPAY-P1 / VEC-PUSH-1 (models M), LMAPI-N2 / CE-F1..F3.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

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
