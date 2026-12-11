# LMAP-AK / LMAP-ADM: browser action risk judge

The pure judge of Lair's browser action risks (commit `dc75b4738`, `/Users/spica4345/Projects/lair`, read only),
ported in the Rust shape (enums, `Option`, `usize`, records):

| piece | Lair source | Pruv |
|---|---|---|
| `BrowserActionRisk`, `BROWSER_ACTION_RISKS` | `src/shared/schedule-lists.ts` | `enum Risk` in the same order (also `SAFE_ORDER`) |
| `BrowserRiskMode`, `BrowserRiskModes`, `BROWSER_RISK_MODE_DEFAULTS` | `src/shared/browser-origins.ts` | `enum Mode`, `struct RiskModes` (one `Option<Mode>` per kind), `default_mode`, `mode_in` |
| `SAFE_ORDER`, `ordered` | `src/desktop/browser/action-risk.ts` | `ordered(found: [bool; 8]) -> Vec<Risk>` (a Set of kinds is a `[bool; 8]` by `slot`) |
| `WORDS`, `classifyWords` | same | `has` / `word` byte loops, `payment_words` .. `account_words`, `pub fn classify_words(text) -> Vec<Risk>` |
| `RiskFacts` | same | `struct RiskFacts` with `rect: Option<Rect>`, `view: Option<View>` |
| `judgeFacts` / `judgeUpload` | same | `judge_facts(facts: Option<RiskFacts>, implicit)`, `judge_upload(facts, button)` |
| `judgePress` | same | `judge_press(facts, kind: PressKey)` |
| `judgeDialog`, `dialogSignature` | same | `judge_dialog`, `dialog_signature -> String` (`trim_lo` / `trim_hi`, `cut_units`) |
| `grantsCover` | same | `grants_cover(origin, risks: Vec<Risk>, grants: Option<Vec<String>>, modes: Option<RiskModes>)` |
| `summarizeText` | same | `summarize_text(text, secret) -> Option<String>` |
| `unit`, `rectRatio` | same | `unit`, `rect_ratio(facts) -> Option<Ratio>` |

Lair's `RiskFacts` also has `type`, `secret`, `dest`, `destKey` and `frameUrl`; the ported functions do not read them,
so the record does not carry them. Not ported (brief): `readFacts`, `RISK_INSPECT_FUNCTION`, `pressKind`, `buildRisk`,
`normalizeAction`, `targetSignature`, `createRiskTokens`.

Hand Rust first (`hand/browserrisk.rs`), then `root.pruv` with the same functions and types in the same order
(37 functions, 8 types, structure diff 0). `root.pruv` has two extra functions, `rank` and `mode_rank`, that only
contracts call (LMAPADM-G1), and `pred fn`s, which emit no code.

## Rule change at dc75b4738

`BROWSER_ALWAYS_ASK_RISKS` is gone, `payment` defaults to `allow`, and `grantsCover` lost its payment line, so payment
follows `modes` / grants like every other kind. 152 of the 867 `grantsCover` cases that name payment changed answer.

## How to run

```
python3 bench/l3/browserrisk/run.py --only structure  # root.pruv vs the hand: fns, types, loops, pushes
python3 bench/l3/browserrisk/run.py --only cases      # Node judge on the Lair lines, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/browserrisk/run.py --only mutants    # 15 string edits of root.pruv
python3 bench/l3/browserrisk/run.py --only perf       # M/L cells vs hand, time and memory (--sizes 2000,50000, --rounds 9)
python3 bench/l3/browserrisk/run.py --random 3000     # everything, 3000 random cases per group
# lanes without the Lair repo: --lair-copy DIR, DIR holding the three files above at dc75b4738
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/browserrisk/run.py --only perf'
```

`PRUVC_RS` picks the compiler binary. `run.py` takes the Lair lines by number and checks each range's SHA-256
(93 lines in 19 ranges) and writes them to `work/lair/risk.ts`; `work/lair/spec.ts` is the same text with the KD edits
applied by regex. `judge.mjs` runs both as written; `harness.rs` prints `hand|pruv` per case.

## Shape

- A risk kind is `Risk`; `slot` / `risk_at` convert to the `[bool; 8]` index and back.
- `modes === undefined` is `None`; a kind without an entry is a `None` field. `grants === undefined` is `None`.
- `facts === null` is `None`.
- `WORDS` regexes have `/i` but no `u`: `\b` and case folding are ASCII, so a byte loop is exact. Hangul / kana / Han
  alternatives are byte substrings (`has`); English alternatives need a word edge on both sides (`word`, `is_word` =
  `[0-9A-Za-z_]`) and ASCII lower-casing of the text byte. `댓글 ?(?:등록|작성)`, `log ?out` and friends are spelled out.
- UTF-16 cuts (`slice(0, 120)` / `slice(0, 200)`) count units over UTF-8 (`units`: 2 for a 4-byte lead, else 1).
- `grant_is` compares `${origin}|${kind}` byte by byte, no string built; `grant_of` picks the kind's literal name.

## Contracts

- `is_space`, `is_word`, `lower`, `units`, `unit`, `is_alert`, `default_mode`, `slot`, `risk_at`, `mode_in`: exact.
- `classify_words`: kinds of rank `< 4`, strictly ascending, length `<= 4`, a text under 3 bytes ⇒ empty. `ordered`:
  strictly ascending kinds whose flag is set, complete (every set flag is in the result), empty iff no flag, upload last.
- `judge_facts`: no facts ⇒ `[unknown]`, `empty` ⇒ `[]`. `judge_upload`: last is upload, no facts ⇒
  `[unknown, upload]`, not a button ⇒ `[upload]`. `judge_press`: as `judge_facts`, plus Space on a non-button ⇒ `[]`.
  `judge_dialog`: alert ⇒ `[]`, all white space ⇒ `[unknown]`.
- `kind_covered`: effective mode allow ⇒ true, ask ⇒ false, not allow and no grants ⇒ false. `grants_cover`: no risks ⇒
  false, true ⇒ no risk's effective mode is ask. Entry `requires` is only the text length bound.
- `cut_units`: `lo <= result <= hi`, char boundary, `max == 0 ⇒ lo`. `summarize_text`: `1 <= len <= len(text)`,
  secret ⇒ none, white space only ⇒ none. `dialog_signature`: length bounds, prefix and separator bytes, `ty` bytes.
- `rect_ratio`: no rect / view or a non-positive size ⇒ none, `x, y` in `0..=1`, `width, height > 0`. No finiteness
  `requires`: a NaN input is outside the Lair callers and is not covered by a case.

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
| Space presses only buttons; Enter also submits a text field and follows a link | intent | same; mutants `space_enter`, `press_space_enter` |
| payment defaults to `allow`; a chosen mode wins over the default | intent | same; mutants `payment_default_ask`, `mode_ignored` |
| `grantsCover([])` is false (`every` on empty would be true) | intent | same |
| `trim()` and `\s` cover Unicode white space | accident for this port | ASCII set: **KD-1** |
| `slice(0, 120)` / `slice(0, 200)` can keep half a surrogate pair | bug | stop before the pair: **KD-2** |
| `unit(-0) = +0` (`Math.max(0, -0)` is `+0` in V8) | accident, kept | `unit` returns `0.0` for `v <= 0` |
| `ordered(new Set(...))` copies in `judgeDialog` | accident, not kept | one `[bool; 8]` |

KD rows (the judge's spec column, `work/lair/spec.ts`):

- **KD-1**: `trim()` and `/\s+/` strip Unicode white space (U+00A0, U+1680, U+2000..U+200A, U+2028/2029, U+202F,
  U+205F, U+3000, U+FEFF); the port uses ASCII 9..13 and 32. Affects `summarizeText`, the empty test of
  `judgeDialog` and `dialogSignature`. Spec = the TS algorithm with an ASCII trim / run.
- **KD-2**: a UTF-16 cut that would end on a high surrogate stops one unit earlier (the result stays valid UTF-8).

## Gap history

- LG-13 (`Vec<String>` entry param on rs/llvm): closed.
- LG-26 (`Option` of an `f64` record as an rs/llvm entry result): closed; the five flag / field entries are gone.
- LG-25 (the runner waited on grants lists): closed; the wait plumbing is removed from `run.py`.
- LMAPI-N2 (run-time `forall` requires of `grants_cover`): gone with the `Risk` / `RiskModes` types.
- Open: LMAPADM-G1 (a `pred fn` cannot test an enum value), LMAPADM-P1..P7 (smoke cells over hand).

## Results (cases and mutants on the Mac, main db273fc2 + LMAP-ADM)

- cases: 56928, 113 of them fixed (C 16943, F 8124, U 3516, P 4038, D 3163, X 3215, G 3710, S 3199, R 11020).
  rs/rust and rs/llvm: 0 unexplained differences. KD-1/KD-2 judged by the spec column: 2043 (X 367, D 37, S 1639),
  the same on both back ends.
- mutants (15): 7 detected by cases, 8 rejected by the verifier:

| mutant | result |
|---|---|
| space_no_tab | rejected (ensures) |
| word_no_digit | rejected (ensures) |
| no_left_edge | detected (1953 cases) |
| no_case_fold | detected (539) |
| drop_2fa | detected (90) |
| context_only_form | detected (476) |
| implicit_any | detected (246) |
| search_ignored | detected (140) |
| space_enter | rejected (ensures) |
| payment_default_ask | rejected (ensures) |
| pair_one_unit | rejected (ensures) |
| sig_cut_201 | detected (60) |
| unit_no_clamp | rejected (ensures) |
| mode_ignored | rejected (ensures) |
| press_space_enter | rejected (ensures) |

## Perf smoke (PC Linux, linuxrun.sh slot 1, main db273fc2 + LMAP-ADM, median of 9 rounds, ratio Pruv / hand)

"Before" is the old i64 shape at the same pin and rule, "after" is this port. Smoke only.

| back end | cell | M before | M after | L before | L after | allocs after, Pruv / hand (M) | peak heap bytes (M) |
|---|---|---|---|---|---|---|---|
| rs/rust | facts | 1.005 | 1.144 | 0.969 | 1.140 | 5576 / 5576 | 8 / 8 |
| rs/rust | grants | 1.082 | 1.039 | 1.073 | 0.997 | 0 / 0 | 0 / 0 |
| rs/rust | signature | 0.782 | 0.707 | 0.662 | 0.711 | 5985 / 5985 | 276 / 276 |
| rs/rust | summary | 0.698 | 0.852 | 0.798 | 0.866 | 7350 / 7350 | 504 / 504 |
| rs/llvm | facts | 0.797 | 0.914 | 0.812 | 0.931 | 7576 / 5576 | 36 / 8 |
| rs/llvm | grants | 1.024 | 1.722 | 0.955 | 1.739 | 4000 / 0 | 120 / 0 |
| rs/llvm | signature | 0.960 | 0.817 | 0.853 | 0.834 | 5985 / 5985 | 276 / 276 |
| rs/llvm | summary | 0.906 | 0.945 | 0.879 | 0.977 | 7350 / 7350 | 504 / 504 |

- Max RSS is equal within 0.2% in every cell.
- rs/llvm `grants` 1.72x / 1.74x: the generated entry collects a new Vec for `risks: Vec<Risk>` and one for the grants
  string views on every call (two allocations; the hand borrows both). LMAPADM-P6 / P7.
- rs/llvm `facts` allocates once more per call than the hand (likely the `Option<RiskFacts>` conversion, LMAPADM-P4 / P5).
