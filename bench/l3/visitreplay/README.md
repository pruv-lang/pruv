# visitreplay

Browser visit history replay, expiry, limits and delete selection (LMAP-KN, re-ported in Rust shape by LMAP-XU),
from Lair `dc75b4738`, `src/desktop/browser/history.ts` and `redactUrlQuery` of `src/desktop/browser/net-redact.ts`.
Compiler base: main `582c3516`.

| Source lines | Ported shape |
| --- | --- |
| history.ts 16-29, 94-95 | `row_units` counts UTF-16 units by walking UTF-8 bytes. `clip_title` is `redact_url_query`, then a cut at 300 units. |
| history.ts 231-238 | `keep_rows(&[RowSize]) -> Kept { total, rows }`. |
| history.ts 241-250, 252-265 | `expire_count` and `limit_drop` count the leading rows to drop. |
| history.ts 279-327 | `replay(&[Line], cutoff, ends_newline) -> Replay { fates, rows, header, file_lines, need_rewrite }`. Each kept `Row` holds the redacted url and the redacted, clipped title; a difference from the line's text marks the file damaged, also for `t` records. |
| history.ts 380-408 | `remove_by_ids`, `remove_by_range(rows, Option<Who>, Range, now)`, `remove_outcome -> Removal`. Index lookup (`has`), file writes and timers stay in the host. |
| net-redact.ts 5-6, 23-37 | `redact_url_query`, copied from textguards. |

## Host side

Reading the file, the empty-text test (`if (text)`), splitting at line feeds and skipping empty lines, `JSON.parse` and
the object test (`LineKind::Bad`), the meta line's `k` / `v` / `scope` test (`LineKind::Meta`), the field type tests,
`originIfKeepable` and the finite `at` and `who` tests (`Line.ok`), and `sid`. A lone surrogate cannot be held in a
Rust `String`, so a text with one is the host's conversion.

## Copied code

The redactUrlQuery block is the text of bench/l3/textguards at commit `96cef898` (LMAP-XT), cut by script and
unchanged: `hand/textguards.rs` lines 18-40, 349-355, 462-464, 466-480, 530-723 are `hand/visitreplay.rs` lines
290-536; `root.pruv` lines 13-42, 451-459, 594-599, 601-620, 687-929 are `root.pruv` lines 382-694.
Functions: space_at, text_of, lower, ci_at, byte_pos, name_byte, ci_word, secret_word, secret_compound,
secret_query_name, hex_value, decode_name, masked_name, has_space, pair_mask, redact_query_into, redact_url_query.

## Structure

Hand Rust was written first; Pruv follows it function by function.

| Function (both files) | Same loops, branches, types and allocations |
| --- | --- |
| utf16_units, row_units, title_cut, clip_title | yes |
| keep_rows, expire_count, limit_drop | yes |
| replay | yes (`rows[row].title = title` is written as a `vec_at_mut` match) |
| remove_by_ids, range_ms, who_matches, remove_by_range, remove_outcome | yes |

Structure differences: 0. Constants are functions in Pruv for the four limits and `text_max`. `text_max` guards the
length `redact_url_query` requires, in both files, because a `pub fn` requires cannot state it for the lines
(LMAPXU-G1).

| Known difference | Judging |
| --- | --- |
| KD-1 | When a surrogate pair straddles UTF-16 unit 300 of the redacted title, JS keeps the first unit. Rust and Pruv cut before that character. The judge drops the trailing lone surrogate and checks the result against a whole-character walk of the redacted text. |

## Run

Needs Node 22.13 or later, Rust, clang and a built `pruvc-rs` (`PRUVC_RS`, `RUSTC`). `run.py` reads the two pinned
files with `git -C $LAIR_REPO show`; `--lair-copy DIR` names a directory holding them instead. It checks the first line
of every range the judge cuts. No Lair text is stored in this folder.

```sh
python3 bench/l3/visitreplay/run.py --only cases --seed 48271
python3 bench/l3/visitreplay/run.py --only mutants
python3 bench/l3/visitreplay/run.py --only perf --rounds 9
```

## Verification

- Mac, seeds 1 and 48271, 5,764 cases each (4,599 base, 1,165 fixed): hand Rust, rs/rust and rs/llvm have 0
  differences. KD-1 covered 73 and 85 inputs.
- 10 mutants, both back ends: expire equality, limit condition and cut at 301 are rejected by the verifier; the rewrite
  threshold, url not redacted, visit title change ignored, `t` record change ignored, clip before redact, range edge
  and who filter are caught by cases.
- Not proven: that `limit_drop` leaves a unit sum within the target, that id selection includes every matching row,
  and the contents of redacted rows. The judge compares full results.

## Perf (smoke only, PC Linux, main 582c3516, 9 rounds, medians; not counted numbers)

| Cell | rs/rust time | rs/llvm time | allocs Pruv/hand (rust, llvm) | peak heap bytes Pruv/hand (rust, llvm) |
| --- | --- | --- | --- | --- |
| replay M (1,000) | 0.975x | 1.428x | 2018/2018, 2017/2018 | 202883/202883, 475811/202883 |
| replay L (10,000) | 0.960x | 1.127x | 20025/20025, 20024/20025 | 2443431/2443431, 4384535/2443431 |
| limit_drop L | 3.471x | 3.423x | 0/0 | 0/0 |
| row_units M | 1.003x | 1.003x | 0/0 | 0/0 |

- limit_drop: the public entry tests `requires forall k: units[k] <= 4294967296` at run time (an i128 loop over the
  10,000 rows with a budget counter in the generated Rust) before the body (LMAPXU-P1, P2).
- replay on rs/llvm: the entry builds a view Vec of the lines on every call and the result's vectors are converted back
  element by element (LMAPXP-P6..P11, GAPFIX20-E1, GAPFIX26-R2; LMAPXU-P5..P8).
