# bench/l3/shared (LMAP-H): small shared decisions

Lair source: /Users/spica4345/Projects/lair at commit **657ef63e** (read only; `run.py` reads the files with `git show`).

## Pieces
| Lair file | Port (hand/shared.rs = root.pruv) |
|---|---|
| src/shared/requests/answer-detail.ts (`ANSWER_DETAILS`, `AnswerDetailFields` default) | `AnswerDetail`, `answer_detail_of`, `answer_detail_or_default` |
| src/shared/i18n/core.ts (`isUiLanguageSetting`, `languageFromPreferred`, `resolveUiLanguage`, `uiLocale`) | `UiLanguageSetting`, `ui_language_setting_of`, `tag_is`, `language_from_preferred`, `resolve_ui_language`, `ui_locale` |
| src/desktop/theme/targets.ts:30-31 `validRef`, with src/logic/theme-values.ts:24-27 (`HOST`, `TARGET_ID`) and src/shared/theme-catalog.ts:109 (`THEME_TARGET_KINDS`) | `is_target_host`, `is_target_ref`, `target_kind_of`, `valid_target_ref` |

There are no Electron APIs and no IO. The global language slot (`setUiLanguage`/`uiLanguage`) is process state, so it is not ported.

## How to run
```
python3 bench/l3/shared/run.py --only cases     # Node judge vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/shared/run.py --only mutants   # 15 string mutants of root.pruv
python3 bench/l3/shared/run.py --only perf      # M = 1e4, L = 1e6 cells vs hand
```
- `--pruvc PATH` (or `PRUVC_RS`) picks a pruvc-rs binary when the tree has none built.
- `--lair-copy DIR` is for lanes without the Lair repo. DIR holds the five files under their `src/` paths.
- Output goes to `work/` (ignored).
- `judge.mjs` runs answer-detail.ts and core.ts as written (Node strips the types). For `validRef` it transcribes the rule and reads the regexes and the kind list from the copied text.

## Structure (hand vs Pruv)
The structure is the same: types, loops, borrows and allocation spots. The only differences are spelling:
- Pruv prints `&Vec<String>` where hand has `&[String]`.
- Pruv expands the `_` arm of `resolve_ui_language` into an explicit `System` arm.
- Hand calls `Vec::with_capacity(n)`; Pruv calls `vec_new` + `vec_reserve(n)`. Both do one allocation.

Exact compares are a byte loop (`same`) over local `[str; N]` tables, the same in both, because Pruv has no str `==`/`match` (LG-6) and no module-level tables (LG-5).

The language list is a `Vec<String>`, which cannot be a host entry parameter yet (LG-13). So `language_from_preferred` and `resolve_ui_language` are private, and the driver `resolve_test(setting, joined, ends)` builds the list (the LMAP-E form). **This row should be revisited when LG-13 lands.**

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
  - An `undefined` list is the empty list.

## Results (2026-12-04, pruvc-rs at c6e83726)
- Cases: 6593 (boundaries + random, seed 1) on rs/rust and rs/llvm, for both hand and Pruv. There are 0 unexplained differences. The spec judged KD-1 in 8 cases and KD-2 in 29.
- Mutants: 15/15 killed. Verify rejected 10, and the judge caught 5 (`tag_is` ×3, preference order, system setting).
- Perf: Mac at load 12-16, because all PC lanes were busy, so the numbers are noisy. Ratio is Pruv / hand.

  | Cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
  |---|---|---|---|---|
  | detail | 0.69 | 1.28 | 1.16 | 1.09 |
  | resolve | 1.10 | 1.01 | 1.12 | 1.15 |
  | target | 1.01 | 1.04 | 0.92 | 0.69 |

  Allocations are the same in every cell (resolve: n+1 per round, none in the others).
