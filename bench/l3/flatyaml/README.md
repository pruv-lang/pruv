# LMAP-BF: rule file frontmatter and flat YAML (Lair @ 7afd7290)

The flat YAML reader Lair uses on other tools' rule files (`parseFlatYaml`, `splitFrontmatter` and their helpers
`splitInline`, `stripComment`, `scalar`), the value readers (`textOf`, `listOf`, `flagOf`, `detailOf`), the Aider
`read:` list (`aiderReads`), and the rule-path test (`pointsAtToolRule`) with `lowerLast` and the four tables derived
from `RULE_PLACES`. Hand Rust first (`hand/flatyaml.rs`), Pruv in the same structure (`root.pruv`), contracts pin the
boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit 7afd7290, `src/backend/migrate/other-tool-rules.ts`)

| Lair source | Port (hand and root.pruv, same order) |
|---|---|
| `RULE_PLACES` (path and shape columns only), `RuleShape`, `RulePlace` | `enum RuleShape`, `struct RulePlace`, `add_place`, `rule_places` (a fixed table as a fn, LMAPAL-G2), `is_named_file`, `is_mode_file`, `is_tree`, `is_mode_tree` |
| `lowerLast` (108) | `is_upper`, `push_lower`, `lower_last` |
| `RULE_FILE_NAMES` (110), `RULE_FILE_PREFIXES` (115), `RULE_DIR_FRAGMENTS` (117), `RULE_DIR_PREFIXES` (118) | `has_text` (the Set as a Vec + linear find), `rule_file_names`, `rule_file_prefixes`, `dir_piece`, `rule_dir_fragments`, `rule_dir_prefixes` |
| `pointsAtToolRule` (121) | `starts_at`, `includes`, `points_at_tool_rule` |
| `splitInline` (138), `stripComment` (153), `scalar` (169) | `is_space`, `trim_start`, `trim_end`, `trim_copy`, `has_line_sep`, `copy_text`, `text_len`, `push_text`, `bom_len`, `split_inline`, `strip_comment` (a view of its input), `scalar` |
| `FrontValue`, `Frontmatter`, `parseFlatYaml` (185) | `FrontValue`, `Entry`, `Frontmatter`, `find_key`, `set_value`, `newline_end`, `line_end`, `next_line`, `skip_line`, `is_key_first`, `is_key_char`, `find_colon`, `key_end`, `value_start`, `item_start`, `is_block_head`, `block_list`, `block_text`, `inline_list`, `parse_entry`, `parse_flat_yaml` |
| `splitFrontmatter` (237) | `SplitFront`, `Cut`, `close_tail`, `front_cut`, `split_frontmatter` |
| `textOf` (251), `listOf` (252), `flagOf` (253), `DETAIL_LIMIT`, `detailOf` (256) | `text_of`, `kept_items`, `one_text`, `list_of`, `is_true_word`, `flag_of`, `detail_limit`, `is_control`, `join_items`, `clean_controls`, `cut_points`, `detail_text`, `detail_of` |
| `aiderReads` (471) | `aider_reads` |

Not ported: `classify` (285), `triggerClass` (269), `collect*` / `walk*` / `addFile` (fs, async), `userBase` (387).

Shapes follow the TS: `Frontmatter { values: Vec<Entry>, broken }` keeps insertion order and a repeated key overwrites
in place (as a JS object does); `split_frontmatter` returns `SplitFront { front: Option<Frontmatter>, body }`; the value
readers take `Option<FrontValue>` (`None` is `undefined`) and `detail_of` returns `Option<String>`. One difference from
the hand: `FrontValue` is `enum FrontValue { Text(String), List(Vec<String>) }` there, and `enum ValueKind` +
`struct FrontValue { kind, text, items }` in root.pruv (LMAPPLAN212-G1). The generated Rust takes the read parameter as
`&Option<FrontValue>` (the hand: `Option<&FrontValue>`).

## Run

```
python3 bench/l3/flatyaml/run.py --only hand      # judge vs hand alone (before root.pruv builds)
python3 bench/l3/flatyaml/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/flatyaml/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/flatyaml/run.py --only perf      # parse / split M 2 KB, L 1 MB; points M 1 path, L 10,000 paths
```

`cases` needs Node 26 and the Lair checkout (`git show 7afd7290:...`), or `--lair-copy DIR` holding the file at that
commit (used on the PC lane). The judge's Lair copy is 214 lines in 9 ranges, each asserted by line numbers and sha256,
plus one appended line exporting the private pieces; `node:fs` / `path` are never loaded. Cases: boundary pins, 33
fixed cases and 2000 seeded random ones (`--seed`, `--random`). Outputs go to `work/` (ignored). Every run also checks
the structure (fns, types and member names in file order; per fn the loop / reservation / push counts).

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

One port bound: the list join inside `detailOf` (`join_items`) stops adding items once the joined text would reach
`LIST_LIMIT` (2^30 bytes), and `detail_of` gives `None` for a single text that long; both keep `string_push_str` in
range and no real input reaches them (the hand has the same checks).

## Results (2026-12-11)

- Source: 214 lines in 9 ranges match 7afd7290.
- root.pruv verifies with proofs on, both back ends.
- Cases (Mac): 2426 (33 fixed). rs/rust, rs/llvm, hand: **0 unexplained differences**. TS != spec cells judged by the KD
  rows: KD-1 127 (Y 66, V 20, C 34, S 5, A 2), KD-3 106 (Y 103, S 3), KD-2 0.
- Structure: 65 fns, 8 types; difference 0 apart from `FrontValue` / `ValueKind`.
- Mutants (rs/rust): 23 of 23 stopped: 19 by cases, 4 by the verifier (`ensures`: `space_set`, `upper_set`,
  `close_first`, `detail_200`).

### Perf

PC Linux lane, 9 alternating rounds, smoke only; ratio = Pruv / hand. "before" is the old shape (old root.pruv and old
hand) on the same lane. Allocation counts and max RSS are equal in every cell.

| cell | rs/rust time | rs/llvm time | peak heap | before rs/rust / rs/llvm time |
|---|---|---|---|---|
| parse:M (2 KB rule file) | 1.061 | 1.186 | 1.199 | 0.914 / 0.875 |
| parse:L (1 MB, 10,000 keys + 10,000-item list) | 1.033 | 1.213 | 1.181 | 0.919 / 1.206 |
| split:M | 1.061 | 1.147 | 1.198 | 0.926 / 0.917 |
| split:L | 1.040 | 1.221 | 1.181 | 1.039 / 1.199 |
| points:M (1 path) | 0.971 | 1.007 | 1.000 | 0.858 / 0.949 |
| points:L (10,000 paths) | 0.984 | 1.049 | 1.000 | 0.825 / 0.948 |

The peak heap ratio comes from the `FrontValue` record (LMAPPLAN212-G1): an `Entry` is 80 bytes against the hand's 56.
The time ratios over 1.0 were not profiled (all under 1.5); each cell has a GAPS row (LMAPADS-P1..P10). Per call the new
shape is faster than the old one in both languages (parse:L about 132 ms against 1.25 s for the hand on rs/rust).

## Contracts

- `rule_places` has 30 rows of at most 64 bytes; the derived tables at most 30; `detail_limit == 200`.
- `push_lower` grows the text by exactly the input length; `lower_last` is never longer than the path.
- `trim_start` / `trim_end` / `bom_len`, `line_end`, `next_line`, `newline_end`, `key_end`, `value_start`,
  `item_start`, `close_tail`, `front_cut`: every position is in range and on a char boundary; the line walk moves
  strictly forward.
- `split_inline`: at most `len + 1` pieces. `strip_comment` / `scalar` / `trim_copy` / `clean_controls`: never longer
  than the input. `join_items`: under `LIST_LIMIT`.
- `set_value`, `block_list`, `block_text`, `inline_list`, `parse_entry`: at most one more key.

## Gaps

- LMAPPLAN212-G1: a payload enum variant cannot hold `Vec<String>`: `FrontValue` is a record with a `ValueKind` tag.
- LMAPAL-G2: `RULE_PLACES` and `DETAIL_LIMIT` as fns.
- R-6e-9: a `Vec<String>` element is a view only as a direct `str` argument of a user fn, hence `copy_text`, `text_len`
  and `push_text` (the hand has them too).
