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

### Perf (Mac, 9 rounds, median; ratio = Pruv / hand)

PC Linux lane: `linuxrun.sh` gave exit 90 (lane off by user), and perf runs on the Mac anyway.

| lane | cell | rs/rust | rs/llvm | allocs (pruv / hand) |
|---|---|---|---|---|
| grokfail (`failureOf` + `causeOf`) | M 200 B | 0.911 | 0.638 | 0 / 0 |
| agyfail (`failureOf` + `causeOf` + `LOST_CONVERSATION`) | M 200 B | 0.885 | 0.712 | 0 / 0 |
| claude (`failureKind` + `failureCause`) | M 200 B | 0.915 | 0.700 | 0 / 0 |
| title (`plainTitle` + `lines`) | M 200 B | 1.000 | 1.336 | 1 / 1 |
| models (`parseModels` + verdict) | M 2 KB / 10 lines | 0.922 | 0.798 | 48 / 48 |
| grokfail | L 1 MB | **1.843** | **1.224** | 0 / 0 |
| agyfail | L 1 MB | 0.626 | 0.471 | 0 / 0 |
| claude | L 1 MB | 0.868 | 0.940 | 0 / 0 |
| title | L 1 MB | **2.048** | **3.418** | 1 / 1 |
| models | L 1 MB / 10,000 lines | **1.131** | 0.815 | 34340 / 34340 |

- models L rs/rust 1.131 > 1.05: the per-model `vec_push(move out, ...)` (LMAPAY-P1, VEC-PUSH-1). No workaround.
- grokfail L and title L are over 1.05 on both back ends with equal allocations: the byte loops of `has_ci` /
  `hook_cut` compile slower than the hand's on a 1 MB miss text (new row LMAPBK-P1). M 200 B, the real error size,
  is under 1.05 except title on rs/llvm (125 vs 167 ns, timer grain). Not worked around.

## Gaps cited

LMAPAH-G1 (struct result, one entry per field), LMAPAL-G2 (`pub const` not exported), LMAPAM-P1 (no Vec-of-records),
LMAPAS-G1 (`Option<String>` param), LG-11 (`Option` / struct result), LG-16, LG-19/20/26, LMAPAR-G1/G2, LMAPBB-G1
(Set as Vec + linear find), LGLLVM6-V1, LMAPAY-P1 / VEC-PUSH-1 (models L), LMAPI-N2 / CE-F1..F3. New: LMAPBK-P1.
