# LMAP-BF: rule file frontmatter and flat YAML (Lair @ 7afd7290)

The flat YAML reader Lair uses on other tools' rule files (`parseFlatYaml`, `splitFrontmatter` and their helpers
`splitInline`, `stripComment`, `scalar`), the value readers (`textOf`, `listOf`, `flagOf`, `detailOf`), the Aider
`read:` list (`aiderReads`), and the rule-path test (`pointsAtToolRule`) with `lowerLast` and the four tables derived
from `RULE_PLACES`. Hand Rust first (`hand/flatyaml.rs`), Pruv in the same structure (`root.pruv`), contracts pin the
boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit 7afd7290, `src/backend/migrate/other-tool-rules.ts`)

| Lair source | Port (hand and root.pruv, same order) |
|---|---|
| `RULE_PLACES` (path and shape columns only) | `place_count`, `place_path`, `place_shape` (fixed table as fns, LMAPAL-G2; shape codes 0 file, 1 tree, 2 file-or-tree, 3 mode-tree, 4 mode-file, 5 aider) |
| `lowerLast` (108) | `is_upper`, `push_lower`, `lower_last` |
| `RULE_FILE_NAMES` (110), `RULE_FILE_PREFIXES` (115), `RULE_DIR_FRAGMENTS` (117), `RULE_DIR_PREFIXES` (118) | `has_text` (the Set as a Vec + linear find), `rule_file_names`, `rule_file_prefixes`, `dir_piece`, `rule_dir_fragments`, `rule_dir_prefixes` (fns over the rows; the judge asserts the derived lists) |
| `pointsAtToolRule` (121) | `starts_at`, `includes`, `points_at_tool_rule` |
| `splitInline` (138), `stripComment` (153), `scalar` (169) | `is_space`, `trim_start`, `trim_end`, `has_line_sep`, `copy_text`, `text_len`, `push_text`, `split_inline`, `strip_comment`, `scalar` + entries `split_inline_texts`, `strip_comment_text`, `scalar_text` |
| `parseFlatYaml` (185) | `struct Value`, `struct Front`, `drop_owner`, `slot`, `set_value`, `struct Lines`, `split_lines`, `skip_line`, `is_key_first`, `is_key_char`, `key_end`, `value_start`, `item_start`, `is_block_head`, `parse_flat_yaml`, `live_items`, `live_owners`, `value_kinds`, `value_texts` + entries `parse_flat_yaml_{keys,kinds,texts,items,owners,broken}` |
| `splitFrontmatter` (237) | `struct Span`, `newline_at`, `close_tail`, `split_span` + entries `split_frontmatter_{has_front,body,keys,kinds,texts,items,owners,broken}` |
| `textOf` (251), `listOf` (252), `flagOf` (253), `DETAIL_LIMIT`, `detailOf` (256) | `text_of`, `list_of`, `flag_of`, `detail_limit`, `is_control`, `joined_of`, `clean_controls`, `cut_points`, `detail_of` |
| `aiderReads` (471) | `aider_reads` |

Not ported: `classify` (285), `triggerClass` (269) (next round on top of this bundle), `collect*` / `walk*` / `addFile`
(fs, async), `userBase` (387). A front value is (kind, text, items): kind -1 undefined, 0 text, 1 list. The value
readers take `(kind, text, items)` params (no `Option<String>` param, LMAPAS-G1).

`Frontmatter` crosses the boundary as one entry per field (LMAPAH-G1): `keys` in insertion order, `kinds` (0 text /
1 list), `texts` (`''` for a list), `items` with `owners` (the index of the key each item belongs to) and `broken`.
`split_frontmatter_has_front` false means no front (the other front entries are then empty). Duplicate keys keep the
first position and take the last value (linear find on `keys`, overwrite in place), as a JS object does; the items of
a list key that is given a new value leave `items` / `owners` (they are marked with owner -1 inside, and `live_items` /
`live_owners` drop them; when no list key was overwritten, the `dead` flag lets the entries hand the vectors back
without a copy).

Inside, a value is `struct Value { kind, text }` in one `Vec<Value>`: an overwrite needs an element write, and
`vec_at_mut` takes only owned aggregate elements (not `String` / `i64`), so `kinds` / `texts` are joined into one
struct and projected back into the two entries by `value_kinds` / `value_texts` (the hand does the same).
`Vec<i64>` owner writes are the element assignment `owners[q] = -1` in `drop_owner` (R-6g9-23, LG-ELEMVIEW; hand
`owners[q] = -1`). The `Value` join stays: a `Vec<String>` element assignment is not in R-6g9-23 yet (LMAPBF-G1).

## Run

```
python3 bench/l3/flatyaml/run.py --only hand      # judge vs hand alone (before root.pruv builds)
python3 bench/l3/flatyaml/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/flatyaml/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/flatyaml/run.py --only perf      # parse / split M 2 KB, L 1 MB; points M 1 path, L 10,000 paths
```

`cases` needs Node 26 and the Lair checkout (`git show 7afd7290:...`), or `--lair-copy DIR` holding the file at that
commit (used on the PC lane). The judge's Lair copy is the exact source lines (214 lines in 9 pieces, each asserted
once against the file) plus one appended line exporting the private pieces; `node:fs` / `path` are never loaded.
Cases: 340 boundary pins plus 2000 seeded random (`--seed`, `--random`). Outputs go to `work/` (ignored). Every run
also checks the structure (fn and struct names of root.pruv and hand in file order).

## Known differences (KD) and the intent / bug / accident split

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent (ASCII port) | `trim()`, `trimStart()` and `\s` also match Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port uses ASCII white space only (`\t \n \v \f \r` and space). | kd1.ts: those calls and `\s` replaced by ASCII-only forms |
| KD-2 | intent (ASCII port) | `toLowerCase()` in `lowerLast` / `pointsAtToolRule` lowers every script (`İ` becomes `i` + U+0307, so lengths change); the port lowers ASCII `A-Z` only. No rule path has a non-ASCII letter, so the tables are the same. | kd12.ts: kd1.ts with an ASCII `toLowerCase` |
| KD-3 | accident | a key `__proto__` matches the key pattern; `values['__proto__'] = 'x'` is ignored, `= [..]` replaces the prototype, and the key never shows in the object. The port keeps it as a plain key. | spec.ts: kd12.ts with `values` made by `Object.create(null)` |

The judge prints four columns (lair.ts, kd1.ts, kd12.ts, spec.ts); a case where lair.ts and spec.ts differ is counted
under the KD row whose edit makes the difference.

Kept as Lair does it (not changed): the `"` case of `scalar` has `.replace(/\\"/g, '"')`, but the slice ends at the
first `"`, so the replace never finds one; the port is the plain slice. JS `.` does not match U+2028 / U+2029, so a
`key: value` line holding one fails the `(.*)$` match (the line is broken); the port checks for E2 80 A8 / A9 on the
line (`has_line_sep`). `for (const char of text)` in `splitInline` (per code point) and the index walk in
`stripComment` (per UTF-16 unit) only test ASCII chars, so bytes give the same cuts. `detailOf`'s
`[...clean].slice(0, 200)` counts code points: the port counts UTF-8 lead bytes and cuts on a code point boundary.
BOM `^﻿` / `charCodeAt(0) === 0xfeff` is the bytes EF BB BF. Keys never start with a digit, so a JS object
never reorders integer keys.

One port bound: `joined_of` (the list join inside `detailOf`) stops adding items once the joined text would reach
`LIST_LIMIT` (2^30 bytes), so the result fits the `string_push_str` room; `detailOf` keeps only 200 code points of it, so
an input under the bound gives the same result (the hand has the same check).

## Results (2026-12-04)

- Source: 214 lines in 9 pieces match 7afd7290 once each.
- root.pruv verifies (`pruvc root.pruv --manifest pruv.json`: ok).
- Cases (Mac): 2393 (L 1, P 381, Y 737, S 438, A 216, V 346, C 274; boundary pins + 2000 random, seed 1).
  rs/rust: **0 unexplained differences**; rs/llvm: **0 unexplained differences**; hand: 0. TS != spec cells judged by
  the KD rows: KD-1 127 (Y 66, V 20, C 34, S 5, A 2), KD-3 106 (Y 103, S 3), KD-2 0 (the cases with non-ASCII
  letters in paths give the same membership either way).
- Structure: 75 fns / structs in root.pruv, 75 in hand, same names in the same order. Diff 0.
- Mutants (rs/rust): 21 of 21 killed, none survived: 15 detected by cases (`key_first`, `key_char_space`,
  `value_tab`, `line_sep`, `strip_hash_space`, `strip_escape`, `strip_last`, `scalar_cut`, `block_digit`,
  `block_indent`, `crlf_line`, `bom_byte`, `close_dots`, `inline_empty`, `roo_prefix`), 2 stopped by the harness's
  owner check (`owner_reset`, `dead_flag`: an item left with a key that is no longer a list; run.py prints these as
  `detected (runner failed)`), 4 rejected by the verifier (`ensures`: `space_set`, `upper_set`, `close_first`,
  `detail_200`).

### Perf (PC Linux lane, 9 rounds, ratio = Pruv / hand)

| cell | rs/rust | rs/llvm |
|---|---|---|
| parse:M (2 KB rule file) | 0.889 | 0.955 |
| parse:L (1 MB, 10,000 keys + 10,000-item list) | 1.032 | 1.100 |
| split:M | 0.867 | 0.922 |
| split:L | 1.056 | 1.092 |
| points:M (1 path) | 1.036 | 0.928 |
| points:L (10,000 paths) | 1.005 | 1.098 |

Allocations per round are equal on rs/rust in every cell; on rs/llvm parse / split make one more per call (330,500
vs 329,500 per round; the entry glue, cause not traced). An earlier run on the same lane read rs/rust parse:L 0.992
and split:L 0.992, so the rs/rust L cells sit within lane noise of 1.0. That first run also found `rule_file_prefixes`
made each row's path before the shape test (29 allocations per call more than the hand, points 1.17); the path is now
made inside the test, as in the hand, and the allocations match.

The L cells spend their time in `slot`'s linear find (10,000 keys, the find is quadratic in both, ~0.8 s per call).
rs/llvm reads 1.09-1.15 on parse:L / split:L across the two runs and 1.10 on points:L; the nearest known row is
LMAPAT-P1 (rs/llvm parse loop 1.06-1.07x, waiting for LG-LLVM-6). The rs/llvm L cells stay off the perf gate until
LG-LLVM-6 merges; the cause was not profiled here. No entry takes a `Vec<String>` in a perf cell, so LMAPAU-P1 is
not measured (`list_of` / `detail_of` stay off the rs/llvm gate by that row).

## Contracts

- `place_count == 30`, `place_path` 6..64 bytes, `detail_limit == 200`; the derived tables have at most 30 rows.
- `push_lower`: the result grows by exactly `hi - lo` bytes. `lower_last`: never longer than the path.
- `trim_start` / `trim_end`: result in `lo..hi` on a char boundary, everything skipped is white space, the byte at the
  new edge is not.
- `split_inline`: 1..`hi - lo + 1` piece ends, the last is `hi`, each end on a char boundary and every end but the
  last is a `,`. `split_lines`: starts / ends in range, on char boundaries, strictly increasing between lines.
- `key_end` / `value_start` / `item_start`, `newline_at`, `close_tail`, `split_span`: each cut in range and on a char
  boundary; `newline_at` is 0..2 and only after an ASCII byte.
- `parse_flat_yaml`: `values` and `keys` have the same length (at most one key per line), `owners` and `items` too; the
  items never outnumber the bytes before the current line (proved per line, so pushes stay in room).
- `slot`: the key count grows by at most one and the result is a valid index; `set_value` keeps every length.
- `clean_controls`: never longer than its input. `joined_of`: under `LIST_LIMIT`.

## Gaps

- LMAPAH-G1: `Frontmatter` (a struct with owned `String` fields) as one entry per field.
- LMAPAL-G2: `RULE_PLACES`, `DETAIL_LIMIT` and the derived tables as fns.
- LMAPAS-G1: no `Option<String>` param; the value readers take `(kind, text, items)`.
- R-6e-9: a `Vec<String>` element is a view only as a direct `str` argument of a user fn (not `len(..)`, not a catalog
  fn's argument), hence `copy_text`, `text_len` and `push_text` (the hand has them too).
- `vec_at_mut` takes owned aggregate elements only and a `Vec<String>` element cannot be assigned: the `Value` struct
  above (LMAPBF-G1, owed after LG-ELEMVIEW).
- LMAPAU-P1: rs/llvm cells whose entry takes a `Vec<String>` (`list_of`, `detail_of`) rebuild the `&[String]` view per
  call; they are not perf cells here, and stay off the rs/llvm perf gate until LG-LLVM-6 merges.
- LMAPAY-P1: by-value `x = vec_push(move x, v)` on a local. rs/rust split:L read 1.056 in one run and 0.992 in the
  other; cited for that cell (kept off the gate until VEC-PUSH-1 merges), no other rs/rust cell is over 1.05.
- LMAPAT-P1 (LG-LLVM-6): the rs/llvm L cells above.
