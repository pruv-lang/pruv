# LMAP-AK: browser action risk judge

The pure judge of Lair's browser action risks (commit `657ef63e`, `/Users/spica4345/Projects/lair`, read only):

| piece | Lair source | Pruv | entry |
|---|---|---|---|
| `BROWSER_ACTION_RISKS` | `src/shared/schedule-lists.ts` | codes 0..7 (payment, delete, send, account, submit, unknown, credential, upload) | constants |
| `BROWSER_ALWAYS_ASK_RISKS`, `BROWSER_RISK_MODE_DEFAULTS` | `src/shared/browser-origins.ts` | `kind == PAYMENT` test, `default_mode` | internal |
| `SAFE_ORDER`, `ordered` | `src/desktop/browser/action-risk.ts` | `ordered(found: [bool; 8])` (a Set of kinds is a `[bool; 8]`) | internal |
| `WORDS`, `classifyWords` | same | `has` / `word` byte loops, `payment_words` .. `account_words`, `words_match` | `pub fn classify_words(text) -> Vec<i64>` |
| `RiskFacts` | same | `struct Facts` (the 14 fields the judges read) | flattened entry params + `has` |
| `judgeFacts` | same | `judge_facts_of` | `pub fn judge_facts(has, 14 facts, implicit)` |
| `judgeUpload` | same | same | `pub fn judge_upload(has, 14 facts, button)` |
| `judgePress` | same | same, kind 0 enter / 1 space | `pub fn judge_press(has, 14 facts, kind)` |
| `judgeDialog` | same | `trim_lo` / `trim_hi`, `is_alert` | `pub fn judge_dialog(ty, message) -> Vec<i64>` |
| `grantsCover` | same | `kind_covered`, `grant_of`, `grant_is` | `pub fn grants_cover(origin, risks, has_grants, grants: Vec<String>, modes: Vec<i64>)` |
| `summarizeText` | same | `utf16_len`, `units` | `pub fn summarize_text(text, secret) -> Option<String>` |
| `unit`, `rectRatio` | same | `unit`, `rect_ratio -> Option<Ratio>` | `rect_ratio_flag` / `_x` / `_y` / `_width` / `_height` (LG-26) |
| `dialogSignature` | same | `cut_units` | `pub fn dialog_signature(ty, message) -> String` |

Not ported (brief): `readFacts`, `RISK_INSPECT_FUNCTION`, `pressKind`, `buildRisk`, `normalizeAction`,
`targetSignature`, `createRiskTokens`.

Hand Rust first (`hand/browserrisk.rs`), then `root.pruv` with the same functions in the same order and the same
`pub` set (39 functions each, structure diff 0).

## How to run

```
python3 bench/l3/browserrisk/run.py --only cases      # Node judge on the Lair lines, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/browserrisk/run.py --only mutants    # 13 string edits of root.pruv
python3 bench/l3/browserrisk/run.py --only perf       # M/L cells vs hand (--sizes 2000,50000, --rounds 9)
python3 bench/l3/browserrisk/run.py --random 3000     # everything, 3000 random cases per group
# lanes without the Lair repo: --lair-copy DIR, DIR holding the three files below at 657ef63e
#   src/shared/schedule-lists.ts  src/shared/browser-origins.ts  src/desktop/browser/action-risk.ts
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/browserrisk/run.py --random 3000 --lair-copy <dir>'
```

`PRUVC_RS` picks the compiler binary. The judge's Lair copy (`work/lair/risk.ts`) holds the exact source lines of the
tables and of every ported function (each asserted to occur once in its file at `657ef63e`) plus one export line; Node
strips the types and runs them as written (`judge.mjs`). Case lines are written by `run.py` to `work/cases.txt` (harness)
and `work/cases.json` (judge); `harness.rs` prints `hand|pruv` per case.

## Unit choice and shape (decided once)

- Kinds are i64 codes in `BROWSER_ACTION_RISKS` order, which is also `SAFE_ORDER`, so `ordered` is "the codes whose flag
  is set, ascending". Modes are ask 0, site 1, allow 2; `-1` means the `modes` object has no entry (or no `modes`), and
  the default (`site` for delete, send, submit, upload, else `ask`) applies.
- `WORDS` regexes have `/i` but no `u`: `\b` and case folding are ASCII, so a byte loop is exact. Hangul / kana / Han
  alternatives are byte substrings (`has`); English alternatives need a word edge on both sides (`word`, `is_word` =
  `[0-9A-Za-z_]`) and ASCII lower-casing of the text byte. `댓글 ?(?:등록|작성)`, `log ?out` and friends are spelled out.
- `summarizeText` and `dialogSignature` cut at UTF-16 units (`slice(0, 120)` / `slice(0, 200)`); the texts are UTF-8,
  so both sides count units with the same byte loop (`units`: 2 for a 4-byte lead, 0 for a continuation, else 1).
- `grantsCover`'s `grants === undefined` is `has_grants = false`; `includes(`${origin}|${kind}`)` is `grant_is` (length,
  `|`, origin bytes, name bytes, no string built). `grant_of` dispatches the kind to its literal name: a `-> ref str`
  function returning a static literal is `type/borrow_signature` (shape note below), so there is no `kind_name`.
- `rectRatio` reads `facts.rect` / `facts.view` only; the entry takes `has_rect`, `rx, ry, rw, rh`, `has_view`, `vw, vh`.

## Contracts

- `is_space`, `is_word`, `lower`, `units`, `unit`, `is_alert`, `default_mode`: exact.
- `classify_words`: strictly ascending codes `< 4`, length `<= 4`, a text under 3 bytes ⇒ `[]`. `ordered`: strictly
  ascending codes `< 8` whose flag is set, complete (every set flag is in the result, `exists`), empty iff no flag,
  `found[7] ⇒ last == 7`.
- `judge_facts`: `!has ⇒ [unknown]`, `empty ⇒ []`, codes in range. `judge_upload`: last code is upload,
  `!has ⇒ [unknown, upload]`, `!button ⇒ [upload]`. `judge_press`: as `judge_facts`, plus `space` on a non-button
  ⇒ `[]`. `judge_dialog`: `alert ⇒ []` (byte formula inlined, LG-2), codes in range.
- `kind_covered`: payment ⇒ false, allow ⇒ true, ask or default-ask ⇒ false, not allow and no grants ⇒ false.
  `grants_cover`: no risks ⇒ false, any payment ⇒ false. Entry `requires`: modes has 8 entries in `-1..=2`, risks are
  codes `< 8` (the TS types).
- `cut_units`: `lo <= result <= hi`, char boundary, `max <= 0 ⇒ lo` (the unit count itself is pinned by cases and the
  `sig_cut_201` / `pair_one_unit` mutants). `summarize_text`: `1 <= len(result) <= len(text)`,
  secret ⇒ none, white space only ⇒ none. `dialog_signature`: `len <= 8 + len(ty) + len(message)`.
- `rect_ratio`: inputs finite (`f64_is_finite`; `getBoundingClientRect` and the view size are finite), no rect /
  view or a non-positive size ⇒ none, `x, y` in `0..=1`, `width, height > 0`.

## TS behaviour: intent, bug, accident

| behaviour | class | port |
|---|---|---|
| `WORDS` `/i` without `u`: ASCII `\b` and ASCII case fold (`ſ`, `K` do not fold) | intent (as written) | same byte loops; cases with `ſ` / `K` / `é` / `한` neighbours |
| a word next to a digit or `_` is not a word (`pay2`, `_send`) | intent | same (`is_word`) |
| context words count only when submitting, in a form or in a dialog | intent | same; mutant `context_only_form` |
| `implicit` makes an Enter in a form a submit only when `inForm` | intent | same; mutant `implicit_any` |
| cross-origin form submit is a risk unless it is a search form | intent | same; mutant `search_ignored` |
| unnamed submit / dialog-or-form button is `unknown` | intent | same |
| upload always carries `upload`, no facts adds `unknown`, kinds in safe order | intent | same |
| payment is always asked (`BROWSER_ALWAYS_ASK_RISKS`), even with mode `allow` | intent | same; mutant `payment_site` rejected |
| `grantsCover([])` is false (`every` on empty would be true) | intent | same |
| `trim()` and `\s` cover Unicode white space | accident for this port | ASCII set: **KD-1** |
| `slice(0, 120)` / `slice(0, 200)` can keep half a surrogate pair | bug | stop before the pair: **KD-2** |
| `unit(-0) = +0` (`Math.max(0, -0)` is `+0` in V8) | accident, kept | `unit` returns `0.0` for `v <= 0` |
| `unit(NaN)` is NaN | not reachable (finite rect / view, `vw, vh > 0`) | `requires` finite inputs |
| `ordered(new Set(...))` copies in `judgeDialog` | accident, not kept | one `[bool; 8]` |

KD rows (the judge's spec column; `judge.mjs` `specSummarize`, `specDialog`, `specSignature`):

- **KD-1**: `trim()` and `/\s+/` strip Unicode white space (U+00A0, U+1680, U+2000..U+200A, U+2028/2029, U+202F,
  U+205F, U+3000, U+FEFF); the port uses ASCII 9..13 and 32. Affects `summarizeText`, the empty test of
  `judgeDialog` and `dialogSignature`. Spec = the TS algorithm with an ASCII trim / run.
- **KD-2**: a UTF-16 cut that would end on a high surrogate stops one unit earlier (the result stays valid UTF-8).

## Gap rows

- **LG-13** (rs/llvm `wait`): the full root stops at exactly
  `codegen/unsupported_type: host entry crate::grants_cover has owned collections in its signature, which have no C ABI`
  (run.py checks it). A copy where `grants_cover` is not `pub` builds; every other cell runs and the G cells print
  `wait`. The rs/llvm perf has no grants lane.
- **LG-2**: `string_eq` is not allowed in a contract, so `judge_dialog`'s `alert ⇒ []` ensures spells the five bytes;
  the body calls `is_alert`, whose ensures is the same byte formula.
- **LG-26**: `Option<Ratio>` with `f64` fields is not an rs/llvm entry result; `rect_ratio` stays internal and five
  entries return the flag and each field (the harness compares all four f64 bit patterns).
- Shape note (no LG id yet, not worked around): a `-> ref str` function returning a static literal with no borrowed
  param is `type/borrow_signature`; `grant_of` dispatches to `grant_is` with the literal instead (hand Rust mirrors it).
- **LMAPI-N2** (perf): rs/rust `grants` M/L 1.13 / 1.09 is the `pub` entry's run-time `requires` (a `forall` over
  `risks` and over the 8 modes in i128 on every call; the body is ~50 ns). Not loosened: the ranges are the TS types.

## Results (PC Linux lane, linuxrun.sh slot 1, `--random 3000`)

- cases: 56815 (C 16943: every WORDS alternative, near misses and ASCII / non-ASCII neighbours, mixed case, random
  phrases; F 8120 / U 3512 / P 4024: every boolean of the facts with name / context / method / origin shapes; D 3153 and
  X 3197: types, empty and white-space messages, 200-unit cuts with pairs; G 3675: modes, grants, origins; S 3187:
  white-space runs, 120-unit cuts with pairs, secret; R 11004: f64 edges incl. `-0`, tiny and huge values).
  rs/rust 0 unexplained differences; rs/llvm 0 unexplained differences, G `wait` 3675 (LG-13).
  KD-1/KD-2 judged by the spec column: 2039 (X 365, D 37, S 1637), the same on both lanes.
- mutants (13): 7 detected by cases, 6 rejected by the verifier:

| mutant | result |
|---|---|
| space_no_tab | rejected (ensures) |
| word_no_digit | rejected (ensures) |
| no_left_edge | detected (1953 cases) |
| no_case_fold | detected (536) |
| drop_2fa | detected (90) |
| context_only_form | detected (476) |
| implicit_any | detected (246) |
| search_ignored | detected (140) |
| space_enter | rejected (ensures) |
| payment_site | rejected (ensures) |
| pair_one_unit | rejected (ensures) |
| sig_cut_201 | detected (55) |
| unit_no_clamp | rejected (ensures) |

- perf (median of 9 rounds, ratio Pruv / hand; same lane run, quietness not checked, so treat 1.0-1.05 as noise):

| back end | cell | n=2000 (M) | n=50000 (L) | allocs Pruv / hand (M) |
|---|---|---|---|---|
| rs/rust | facts | 1.037 | 1.020 | equal |
| rs/rust | grants | 1.133 | 1.094 | 0 / 0 (LMAPI-N2) |
| rs/rust | signature | 0.840 | 0.795 | equal |
| rs/rust | summary | 0.828 | 0.849 | equal |
| rs/llvm | facts | 0.828 | 0.827 | equal |
| rs/llvm | grants | wait (LG-13) | wait | |
| rs/llvm | signature | 0.881 | 0.875 | 7871 / 5985 |
| rs/llvm | summary | 0.930 | 0.940 | 8076 / 7350 |

  The extra rs/llvm allocations are the result hand-over at the entry (`PruvOwned` / `Option<String>` copied into a
  Rust `String`, PERFRM4-E3 shape); both cells are still under 1.0.
