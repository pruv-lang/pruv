# bench/l3/shared (LMAP-H, re-pinned and reshaped by LMAP-AAD): small shared decisions

Lair source: commit **dc75b4738** (read only; `run.py` reads it from `$LAIR_REPO`, default `~/Projects/lair`, with `git show`, and checks every judged line range by number and sha256).

## Pieces
| Lair file | Port (hand/shared.rs = root.pruv) |
|---|---|
| src/shared/requests/answer-detail.ts 1-15 (`ANSWER_DETAILS`, `AnswerDetailFields` default) | `AnswerDetail`, `answer_detail_of`, `answer_detail_or_default` |
| src/shared/i18n/core.ts 12-35, 57-59 (`UI_LANGUAGES`, `UI_LANGUAGE_SETTINGS`, `isUiLanguageSetting`, `languageFromPreferred`, `resolveUiLanguage`, `uiLocale`) | `UiLanguageSetting`, `ui_language_setting_of`, `tag_is`, `language_from_preferred`, `resolve_ui_language`, `ui_locale` |
| src/desktop/theme/targets.ts:28-29 `validRef`, with src/logic/theme-values.ts:24-27 (`HOST`, `TARGET_ID`) and src/shared/theme-catalog.ts:132 (`THEME_TARGET_KINDS`) | `is_target_host`, `is_target_ref`, `target_kind_of`, `valid_target_ref` |

There are no Electron APIs and no IO. Not ported:
- the global language slot (`setUiLanguage`/`uiLanguage`): process state, host;
- `pluralEn` (core.ts 135-141) and `themeImportName` (theme-values.ts 37-46): added after the old pin, outside this port.

## How to run
```
python3 bench/l3/shared/run.py --only structure # hand vs root.pruv: fns, types, loops / reservations / pushes
python3 bench/l3/shared/run.py --only cases     # Node judge vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/shared/run.py --only mutants   # 20 string mutants of root.pruv
python3 bench/l3/shared/run.py --only perf      # M = 1e4, L = 1e6 cells vs hand
```
- `--pruvc PATH` (or `PRUVC_RS`) picks a pruvc-rs binary when the tree has none built.
- `--lair-copy DIR` is for lanes without the Lair repo. DIR holds the five files under their `src/` paths.
- Output goes to `work/` (ignored).
- `judge.mjs` runs answer-detail.ts and core.ts as written (Node strips the types). `validRef` runs from `target-ref.ts`, which `run.py` writes from the checked lines of the three theme files (only `export` is added).

## Structure (hand vs Pruv)
`--only structure` reports 0 differences over 15 fns and 5 types. Entries take the Rust shape: `language_from_preferred` and `resolve_ui_language` take the `Vec<String>` list, `index_in` returns `Option<usize>`, bytes are `u8`, positions are `usize`, and exact compares are `==` (hand) / `string_eq` (Pruv).

One language-forced difference: `index_in` is `const N: i64` in Pruv and `const N: usize` in hand (GAPS LMAPPLAN165-G1). The tables are local `[str; N]` values because there are no module-level tables (LG-5) and no `[str]` slices (LMAPCB-G1).

## Intent / bug / accident
- **Intent:**
  - The three value tables, with simple as the default.
  - An explicit `ko`/`en` setting wins. Otherwise the first preferred tag that is `code`, `code-*` or `code_*` after trim and lowercase is used, else en.
  - The locale is en-US for en and ko-KR otherwise.
  - `validRef` checks host `local` or `h-` + 1..64 of `[0-9A-Za-z_-]`, id 1..128 of `[0-9A-Za-z_.:-]`, and kind set/session.
- **Accident kept:**
  - A regex `$` without the m flag, so a trailing `\n` fails.
  - `\0` inside a tag is not trimmed.
- **Accidents not kept (known differences, judged by the spec):**
  - KD-1: TS `toLowerCase` maps U+212A KELVIN SIGN to `k`, so `Ko` is ko in TS. The port folds ASCII only and returns en.
  - KD-2: TS `trim()` also strips Unicode white space (NBSP, U+FEFF, Zs, U+2028/9). The port trims ASCII 9..13 and 32.
  - Spec judge for both: BCP 47 tags are ASCII.
- **Boundary decoding (by design):**
  - `unknown` values in `isUiLanguageSetting`/`validRef` and `String(raw)` are typed at the boundary.
  - An `undefined` list is the empty list, and an `undefined` setting is `None`. The harness does both.

## Results
(2026-12-10, LMAP-AAD, tree on main a0128edc)
- Cases: 7292 = 6593 generated (seed 1: A 33, F 4, S 32, L 3476, T 3048) + 699 fixed, on rs/rust and rs/llvm, hand and Pruv. 0 unexplained differences. The spec judged KD-1 in 8 cases and KD-2 in 29.
- Mutants: 20/20 killed (14 rejected by the verifier, 6 caught by the judge).
- Structure: 0 differences (15 fns, 5 types).
- Perf smoke (home PC, WSL; Pruv / hand, 9 alternating rounds, M = 1e4, L = 1e6). No cell allocates (0 allocs, 0 peak heap for hand and Pruv). `resolve` now scans a ready `Vec<String>` of misses with its one hit last; before, the cell built the list per call (n+1 allocations) and its inputs hit `en` early.

  | Cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
  |---|---|---|---|---|
  | detail | 1.46 | 0.88 | 0.96 | 1.05 |
  | resolve | 0.89 | 0.88 | 0.91 | 0.93 |
  | target | 1.01 | 1.02 | 0.95 | 0.98 |

  `detail` M on rs/rust is unstable between runs (0.42 in an earlier run of the same code; hand moved 52 us -> 27 us).
