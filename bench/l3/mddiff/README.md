# LMAP-HS: markdown change pairing and comment anchors

Ported from Lair commit `08544590`. The judge copies the cited TypeScript lines, asserts each one
against the pinned copy, then runs them. The CodeMirror `diff` call is a stub that replays the change
ranges of the case. Test keys are registered so one item encodes to 1 or 2 UTF-16 units, and the
original `encode` builds the position tables. Node is only the output judge and the case generator.

## Pieces

| Source | Lines | Port |
|---|---:|---|
| `renderer/md-changes/diff.ts` | 20, 27 | `max_total_chars`, `max_label_versions` |
| same file | 62-65, 68-84 | `ceil_item`, `diff_ranges` |
| same file | 93-125, 128-130, 368-385 | `compare_blocks`, `exceeds_limit`, `label_indexes` |
| `renderer/comment-anchor.ts` | 5-6, 9-16 | `before_context`, `after_context`, `matches` |
| same file | 19-25, 28-31 | `message_anchor`, `find_message_anchor` |
| same file | 33-37, 43-49, 52-57 | line count in `floor_range`, `document_anchor`, `find_document_anchor` |
| `shared/comments-types.ts` | 8, 10 | `comment_quote_max`, `comment_context_max` |

Left to the host: the CodeMirror diff and `encode`, `blockKey`, markdown block parsing, block type
codes, DOM work, `isDocumentAnchor`, `textOffsets`, and passing `version` / `bufferVersion` through.

## Interface

- Change ranges are UTF-16 units (four parallel arrays); a `u2i` table ends with the item count.
- Versions are flattened; every `*_ends` array holds cumulative exclusive end offsets, and change
  ranges and `u2i` tables are given per consecutive version pair. The `requires` clauses state the
  valid ranges.
- `compare_blocks` returns flat `[op, before index, now index]` triples: 0 same, 1 mod, 2 add,
  3 del; a missing index is -1.
- Anchor builders return four UTF-8 byte positions: quote `[from, to)`, prefix `[prefix, from)`,
  suffix `[to, suffix)`. A document anchor adds UTF-16 positions and a 1-based line number.
- Search results are UTF-16 units. `find_document_anchor` takes `|anchor_from| <= 2^53`.

## Known differences

An independent spec judge computes the selection bounds and the search context. Counts are per back
end with seed 1 and 700 random rounds; one case can fall under several rows.

| Row | Behaviour of the UTF-8 port | Cases |
|---|---|---:|
| KD-1 | A supplementary-plane character cut by the 32-unit context limit is left out whole (build and search). | 30 |
| KD-2 | A quote start inside a surrogate pair is rounded down, the 500-unit cap is counted from there, and the end is rounded down too. | 80 |
| KD-3 | When both selection positions are negative the quote end is clamped to 0 (Lair's negative `slice` end counts from the back). | 14 |

The blank-quote test uses the full JavaScript `trim()` set. Fixed cases include Hangul,
supplementary-plane characters, every whitespace character, overlapping quotes, distance ties,
0-11 versions and the 600,000 / 600,001 unit boundary.

## Structure

Hand Rust and Pruv have the same functions in the same order, loops, borrows and allocation spots.

| Functions | Ownership, loops, allocation |
|---|---|
| four constants, `ceil_item`, `byte_units`, `char_width`, `js_space` | scalars or read-only input, branches only |
| `diff_ranges` | six read-only arrays, one pass, result reserved at four slots per range |
| `compare_blocks` | eight read-only arrays; a range vector and an op vector; the sentinel range is one extra loop turn |
| `unit_count`, `exceeds_limit` | byte walk over a borrowed string, no allocation |
| `label_indexes` | borrowed string list and arrays; length check first; per version one label buffer and one compare |
| `before_context`, `after_context`, `floor_range`, `has_quote` | byte positions in a borrowed string; `floor_range` counts newlines on the way to the start |
| `message_anchor`, `document_anchor` | share `floor_range` and `has_quote`; `Option` of a scalar record |
| `bytes_equal`, `matches` | byte compares, no substring copy |
| `find_message_anchor`, `find_document_anchor` | one byte walk that tracks UTF-16 units; overlapping matches; no allocation |

Hand Rust walks bytes as `u8` with `usize` positions; Pruv string indexes and bytes are `i64`.
The label result is `Vec<i64>` in hand Rust and an owned `[i64]` in Pruv (`alloc(n, v)` is
`vec![v; n]`).

| Language or checking limit | Effect |
|---|---|
| LGCF-E1, LMAPGS-E1 | Contracts cannot call loop functions: they pin input ranges, output bounds, the exact ASCII limit and boundary inputs that must yield a result; general UTF-16 behaviour is checked by the judge. |
| LMAPCA-G1, no `str::find` | No built-in substring search; both sides use the same byte compare loops. |
| CS-G2 / LG-24 | A string `subview` needs a char-boundary proof, so anchors return byte positions. |
| LMAPHA-G1 | No per-byte UTF-8 validity facts: width steps are capped at the end (never cuts valid UTF-8). |
| No value `if` in contracts | A range bound that differs for the first version is written as two `requires`. |

`label_indexes` states each per-element bound over that version's own range. An earlier form
(`forall` over the whole table with a guard) rescanned the table once per version in the run-time
entry check and measured 2.72x / 2.68x of hand Rust.

## Run

Needs Python 3, Node 22.13+, rustc, pruvc-rs and clang for the LLVM back end (`PRUVC_RS`,
`PRUV_CLANG`). `--lair-copy` defaults to `_lair` in this folder; if that folder is missing the
sources come from `git show` in `LAIR_REPO` or a sibling `lair` checkout.

```sh
python3 bench/l3/mddiff/run.py --only cases --seed 1 --random 700
python3 bench/l3/mddiff/run.py --only mutants
python3 bench/l3/mddiff/run.py --only perf --rounds 9
```

Result: both back ends, 5,769 cases each, 0 unexplained differences; 3/3 mutants caught.

Perf, smoke only (PC Linux, 5 rounds, median Pruv / hand time; not a gate):

| L cell | rs/rust | rs/llvm | allocations per call (hand / rs/rust / rs/llvm) |
|---|---:|---:|---|
| `compare_blocks`, 10,000 blocks each side | 1.47x | 1.32x | 15 / 15 / 15 |
| `label_indexes`, 9 versions | 1.18x | 1.11x | 105 / 105 / 105.05 |
| `find_document_anchor`, 1 MiB repeated quote | 0.63x | 0.73x | 0 / 0 / 0 |

The two cells above 1.0x are owed to the quiet remeasure. The Pruv numbers include the run-time
`requires` checks of the public entry.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 4.0-4.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | compare_blocks L | 1.450 (1.406-1.463) | over hand in every run |
| rs/rust | label_indexes L | 1.175 (1.163-1.176) | over hand in every run |
| rs/rust | find_document_anchor L | 0.773 (0.769-0.775) | at or under hand |
| rs/llvm | compare_blocks L | 1.352 (1.346-1.360) | over hand in every run |
| rs/llvm | label_indexes L | 1.114 (1.109-1.118) | over hand in every run |
| rs/llvm | find_document_anchor L | 0.693 (0.691-0.697) | at or under hand |
