# LMAP-T: document chunks

Two pieces of Lair (commit `dc75b4738`, `/Users/spica4345/Projects/lair`, read only; re-pinned and re-shaped by
LMAP-ADA, the judged text is unchanged from the first pin):

| piece | Lair source | Pruv entry |
|---|---|---|
| `splitText(text, max)` | `src/documents/chunker.ts:7-22` | `pub fn split_text(text: str, max: usize) -> Vec<String>` |
| `joinRangeParts(parts)` | `src/documents/context.ts:103-113` | `pub fn join_range_parts(parts: Vec<String>) -> String` (R-6f-9) |

Hand Rust first (`hand/chunks.rs`), then `root.pruv` with the same functions in the same order (`run.py --only
structure`: 0 differences over 13 fns; neither side declares a struct or enum). Bytes are `u8`, positions and unit
counts `usize`, "not found" is `Option<usize>`.

## How to run

```
python3 bench/l3/chunks/run.py --only cases      # Node judge on the Lair lines, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/chunks/run.py --only structure  # fns and types of root.pruv against the hand
python3 bench/l3/chunks/run.py --only mutants    # 19 string edits of root.pruv
python3 bench/l3/chunks/run.py --only perf       # M/L cells vs hand, time and memory (--sizes 2000,50000, --rounds 9)
# lanes without the Lair repo: --lair-copy DIR, DIR holding src/documents/chunker.ts and context.ts at dc75b4738
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/chunks/run.py --only cases --lair-copy <dir>'
```

`PRUVC_RS` picks the compiler binary (default: the checkout's release build). The judged line ranges are asserted by
line number and sha256; no Lair text is committed. The judge's copy (`work/lair/chunks.ts`) is those ranges as they
are (both functions are already `export`ed), and `work/lair/spec.ts` is the same text with each of its 3 `.trim()`
calls replaced by an ASCII-set strip (the hit count is asserted). Node strips the types and runs both.

## Unit choice (decided once)

Both functions use JS `.length`, `lastIndexOf`, `charCodeAt` and `slice`: UTF-16 units. The texts are UTF-8 here, so
both sides count units with the same byte loop, `width(c)`: 0 for a continuation byte (128..=191), 2 for a 4-byte lead
(>= 240, a surrogate pair), else 1. No `encode_utf16` on either side. Lone surrogates cannot occur (the inputs are
valid UTF-8 strings), so "unit `cut - 1` is a high surrogate" is exactly "unit `cut - 1` is the first unit of a
4-byte char" (`high_before`). A unit index inside a char maps to the next char start (`byte_at`); that only happens
after the step back, which moves the cut to the char start anyway.

## Structure

`rest` is the byte range `lo..hi` of `text` (no string per loop turn). `trim()` is `trim_start` / `trim_end` over the
range, `rest.length > max` is `longer_than` (stops at the first unit past `max`), `lastIndexOf(ch, max)` is
`last_unit_of`, the two "below half of max" tests are `cut_of`, the surrogate check is `high_before`, the unit-to-byte
cut is `byte_at`, each kept piece is one `piece` copy. `joinRangeParts` builds `full` with `, `, returns it when
`units(full) <= 400`, else keeps parts while `next + 3 <= 400` and appends `, …` (U+2026, one unit). `next` is tracked
as a unit count `size`.

## Contracts

- `width`, `is_space`: exact.
- `units`: `0 <= result <= 2 * len(s)`, all ASCII ⇒ `result == len(s)`.
- `trim_start` / `trim_end`: bounds, char boundary, every skipped byte is white space, the stop byte is not.
- `longer_than`: `result ⇒ lo < hi`; all ASCII ⇒ `result == (hi - lo > max)`.
- `last_unit_of`: a found unit is `<= max`; all ASCII ⇒ it holds `ch` and no later byte up to `max` does (None ⇒ no
  byte up to `max` does).
- `cut_of`: a kept cut is `<= max` and at least half of it.
- `high_before`: all ASCII ⇒ false. `byte_at`: `lo < result <= hi`, char boundary, all ASCII ⇒ `result == lo + cut`.
- `piece`: exact copy. `split_text`: `len(result) <= len(text)`, empty text ⇒ empty result; loop `decreases hi - lo`.
- `join_range_parts`: no parts ⇒ empty; the second loop keeps `0 <= size <= 397` (the `+ 3` room). The 400 limit,
  the `, ` join, the `+ 3` and the `, …` tail are pinned by the judge cases and the mutants (below), not by an ensures:
  LG-14 (an entry contract over `Vec<String>` element text is weak).
- No contract is also true of an always-empty result except the `len(parts) == 0` / `len(text) == 0` ones, which
  only pin the empty input.

## TS behaviour: intent, bug, accident

| behaviour | class | port |
|---|---|---|
| cut at last `\n` <= max if `cut >= max * 0.5`, else last space, else `max` | intent | same; `2 * u >= max` integer compare in `cut_of` (no float, no LG-20) |
| step back one unit when unit `cut - 1` is a high surrogate | intent | same (`high_before`) |
| `trim()` both sides of every piece and of the rest | intent | ASCII set: **KD-1** |
| `max <= 0`, or `max == 1` with the rest starting with a 4-byte char: `cut` becomes 0, `rest` never shrinks, the loop never ends | bug | **KD-2**: `requires 2 <= max` |
| `filter(Boolean)` / `if (rest)`: drops empty pieces | intent, but a piece is never empty (rest is trimmed, `cut >= 1`) | kept (`if b > a`); its mutant is equivalent |
| `next` is a new string each loop turn just to read its length | accident, not kept | unit counter `size` |
| `kept ? … : part`: leading empty parts get no separator (`['', 'a']` keeps `a`, not `, a`) | accident, kept | `len(kept) > 0` like the TS |
| first part alone too long: `kept` stays empty, result is just `, …` | intent (pinned) | same; judge cases at 394..402 units |

KD rows (the judge's spec column, from `spec.ts`):

- **KD-1**: the TS `trim()` strips Unicode white space (U+00A0, U+1680, U+2000..U+200A, U+2028/2029, U+202F,
  U+205F, U+3000, U+FEFF); the port strips ASCII 9..13 and 32 only. Spec = the TS algorithm with an ASCII trim.
  2949 of 30832 cases differ from the TS column and match the spec column on both lanes.
- **KD-2**: the brief asks for `max >= 1` (as LMAP-D KD-1). At `max == 1` the TS also loops forever when the rest
  starts with an astral char (cut 1 → stepped back to 0), so the port requires `2 <= max` (and `max <= 2^40` for the
  `2 * cut` overflow check). The judge never calls `max < 2`.

## Gap rows and language-forced spots

- **LG-24** shape: `if cut < 1 { cut = 1; }` after the step back, on both sides. Unreachable on valid UTF-8 (no 4-byte
  lead before a found `\n` / space, and `max >= 2`), but the prover reads bytes raw and cannot see it through the unit
  walk, so `byte_at`'s `1 <= cut` needs it.
- **LMAPE-G6**: facts about `Vec<String>` elements are not carried, so each push in `join_range_parts` keeps a guard
  that the text stays within 2^40 bytes (never false for real input), on both sides.
- **LG-14**: the join contract cannot pin element text of a `Vec<String>` param (see Contracts).
- **K14G2-S1**: on rs/llvm `join_range_parts` takes `&[String]` and returns `PruvText`; the harness reads it with
  `.as_str()`, one line for both back ends.
- Lifted since the first port (PLAN-203 repro r1): **LG-27** (a bare `Vec<String>` is now an entry result, so the
  `split_text_test` driver and its joined-text packet are gone) and **L-LG13** (rs/llvm builds `Vec<String>` params).

## Results (PC Linux lane, linuxrun.sh; main 1e3b810a + LMAP-ADA, 2026-12-11)

- cases: 30846 (14 of them fixed: empty and all-white-space text, text of exactly `max` units, `max == 2` with a
  4-byte char at the cut, no parts, one part, full joins of 400 and 401 units). T 27484: all texts of up to 5 of `a`,
  space, `\n`, 🦀, é at max 2..7, cut shapes at and around `max` and `max / 2`, 3000 random short + 500 long texts with
  Unicode spaces at max up to 1200. J 3362: full join at 399/400/401 units, kept + 3 at 400/401, first part 394..402
  units, emoji parts, leading empty parts, 3000 random lists. rs/rust and rs/llvm: 0 unexplained differences; 2949
  cases are KD-1 (judged by the spec column).
- structure: 0 differences over 13 fns (no types on either side).
- mutants (19): 11 detected by cases, 7 rejected by the verifier, 1 equivalent (`keep_empty`, see above):

| mutant | result |
|---|---|
| limit_401 / limit_bytes | detected (28 / 299 cases) |
| room_2 | rejected (invariant_preserved) |
| room_ge | detected (251) |
| sep_count_1 | detected (2130) |
| tail_ascii | detected (2463) |
| kept_by_count | detected (54) |
| pair_one_unit | rejected (ensures) |
| half_strict | detected (525) |
| no_newline_first | detected (1202) |
| search_below_max | rejected (ensures) |
| no_pair_step | detected (3049) |
| keep_empty | survived, equivalent |
| no_piece_trim | detected (3145) |
| space_no_tab | rejected (ensures) |
| last_keep_empty | rejected (call_requires) |
| longer_ge | rejected (ensures) |
| none_as_zero | rejected (invariant_entry) |
| trim_one_side | detected (3145) |

- perf, smoke (median of 9 alternating rounds, ratio Pruv / hand; max RSS equal on every row):

| back end | cell | n=2000 (M) | n=50000 (L) | allocs / peak heap |
|---|---|---|---|---|
| rs/rust | split | 0.892 | 0.895 | equal |
| rs/rust | join | 0.970 | 0.996 | equal |
| rs/llvm | split | 0.925 | 0.935 | equal |
| rs/llvm | join | 1.017 (LMAPADA-P1) | 1.003 (LMAPADA-P2) | +1 alloc per round, peak heap equal |
