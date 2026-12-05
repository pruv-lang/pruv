# DOCX block and HTML rules

This LMAP-HQ bundle ports the pure DOCX tree rules from Lair
`9f9b2ef1:src/documents/docx.ts`. The Node judge checks the copied lines against
that source before executing them. The benchmark starts with already parsed
nodes and decoded text/attributes. The host retains `parseHtml` (including
`VOID`), mammoth, `docxParts`, `extractDocx`, ZIP processing, chunking, image
counts, and UTF-16 block length reporting.

## Entry points and shape

| Piece | Hand Rust and Pruv structure |
| --- | --- |
| `decode_entities` | Byte scan with bounded numeric accumulation, direct checks for six names, and one output builder |
| `escape_html`, `escape_attr` | Byte scan, copying untouched UTF-8 runs and appending matched replacements to one builder |
| `collapse_text` | Trim exact JS whitespace at the edges, then fold horizontal runs and whitespace next to LF in one scan |
| `inline_text` | Forward child-range recursion with one builder and a start offset for each call |
| `collect_blocks`, `block_text` | Recursive walk with list and table modes. Return interleaved node/kind pairs, then fetch each reported block's text by pair |
| `render_html` | Forward child-range recursion with one builder, cell context, and node-indexed numbers |

`hand/docxblocks.rs` starts with borrowed Rust slices and walks strings with
`u8` bytes and `usize` offsets. `root.pruv` uses signed byte/offset expressions
and a decreasing measure of node count minus node index. Both use the same
passes, borrowed input columns, and builder allocation points. Pruv/LLVM's
owned ABI result is read as a slice by the harness.

Each node has columns `kind`, `first`, `count` and `text`. Rendering also
takes `colspan`, `rowspan`, `href`, and `numbers` (zero means absent).
The roots occupy the first `roots` slots. A node's direct children are the
contiguous range `first .. first + count`, strictly after their parent.
The tag codes are the zero-based positions in the judge's `tags` array,
with unknown tags treated as containers. Block codes 1–4 mean p, h, li, tr.
The result order gives each block's one-based number. The harness supplies
the oracle's numbers independently when exercising the renderer.

Wrong column lengths or an invalid entry index return an empty result.
Out-of-range or backward child spans are treated as empty. Traversal uses
the native call stack and assumes document-sized nesting. Both ports mirror
the Pruv builder's capacity bound of 2^40 elements. At that implementation
limit the tree builders can omit output that lacks append headroom and the
scalar decoder requires four bytes of headroom. These guards lie outside the
document and smoke case sizes.

## Oracle semantics

- Intent preserved includes paragraph/heading numbering, HTML escaping,
  tag and attribute allowlists, direct nested-list handling, table section
  traversal, and the image marker `[그림]`.
- Source quirks preserved include call-local spaces before p/div/li even
  when the child is empty, exact separator-only row removal, and omission of
  unnumbered li content inside a cell.
- KD-1 (UTF-16 representation) emits one U+FFFD for each numeric surrogate
  entity, including adjacent high/low entities. Lair produces UTF-16 code
  units that can combine into a scalar. The judge substitutes the per-entity
  result in these cases.
- KD-2 (prototype lookup accident) preserves `&constructor;` literally,
  with its original case. Lair's property lookup inherits the constructor
  function. The judge enforces the literal result.

LMAPFA-G1 was encountered when passing a borrowed `Vec<String>` element
directly to the builder builtin. Both ports use a small borrowed-text append
helper. LMAPGH-P1 and LMAPEZ-C1 concern per-element entry contracts. This
bundle checks column lengths and local ranges without those contracts.
LMAPHE-S1 is avoided by keeping Rust byte walks in native types.

## Structure diff against hand Rust: 0

Each function has the same passes, branches, borrows and builder allocation
points on both sides.

| Function (same name on both sides) | Walk and ownership in both | Allocations in both | Diff |
| --- | --- | --- | --- |
| `lower`, `digit`, `horizontal`, `escapes`, `list`, `heading`, `section`, `https` | scalar predicates | none | 0 |
| `ci_at`, `entity_code` | one bounded byte loop; six direct name checks | none | 0 |
| `decode_entities` | outer byte loop, inner name/number loop, run copies | one builder, capacity `len(s)` | 0 |
| `escape_piece`, `escape_into` | one byte loop, run copies, builder moved through | none of their own | 0 |
| `escape_html`, `escape_attr`, `collapse_text` | one call into the `_into` walk | one builder, capacity `len(s)` | 0 |
| `space_at`, `space_before` | direct byte compares | none | 0 |
| `collapse_into` | trim front, trim back, one fold loop with an inner space loop | none of its own | 0 |
| `push_tag`, `append`, `span_into`, `anchor_href` | builder moved in and out | none of their own | 0 |
| `children`, `shape` | fixed two-element range; length checks | none | 0 |
| `inline_into` | child loop with recursion, one builder | none of its own | 0 |
| `inline_text` | guard, then `inline_into` | one builder | 0 |
| `separators_only` | one loop in steps of three bytes | none | 0 |
| `row_text` | cell loop | one row builder, one value builder per cell | 0 |
| `block_text` | row or inline text, then collapse | raw text plus collapsed result | 0 |
| `collect_node`, `collect_blocks` | recursion with a mode code, `Vec` moved through | one pair `Vec`, per-block text from `block_text` | 0 |
| `render_node`, `render_html` | recursion, two child loops, builder moved through | one builder | 0 |

Spelling differences that do not change the shape: Pruv widens bytes and
offsets to `i64` where hand Rust keeps `u8` / `usize` (the LMAPHE-S1 shape
row; timings compare against the native walk), `match` arms are `if` chains,
the surrogate replacement is an explicit branch where hand Rust uses
`char::from_u32`, and the inner space loop uses a local index.

## Results (2026-12-05, PC Linux)

- Cases: 2,908 on each of rs/rust and rs/llvm, 0 unexplained differences.
  Spec-judged: 35 surrogate (KD-1), 12 `&constructor;` (KD-2).
- Mutants: 3 of 3 killed (`entity_upper_hex` by 17 cases, `anchor_prefix` by
  22 cases, `escape_quote` by verification).
- Perf: smoke, PC Linux, 5 rounds, median. Smoke only, owed to REMEAS-n.

| Cell | Back end | Hand (ns) | Pruv (ns) | Pruv / hand |
| --- | --- | ---: | ---: | ---: |
| `render_html` L, 50,000 nodes | rs/rust | 1,202,251 | 1,025,736 | 0.853 |
| `escape_html` M, 4 MiB | rs/rust | 3,588,925 | 3,027,701 | 0.844 |
| `decode_entities` M, 4 MiB | rs/rust | 3,009,261 | 2,981,802 | 0.991 |
| `render_html` L, 50,000 nodes | rs/llvm | 1,273,092 | 985,942 | 0.774 |
| `escape_html` M, 4 MiB | rs/llvm | 3,841,560 | 4,106,433 | 1.069 |
| `decode_entities` M, 4 MiB | rs/llvm | 2,886,272 | 3,651,740 | 1.265 |

## Run

With the release Rust Pruv compiler, Node 22.15 or later, Python 3, rustc,
clang, and the verifier's solver installed, run from the repository root.

```sh
python3 bench/l3/docxblocks/run.py --only cases
python3 bench/l3/docxblocks/run.py --only mutants
python3 bench/l3/docxblocks/run.py --only perf --rounds 5
```

`PRUVC_RS`, `RUSTC`, and `CLANG` can select existing tools. The cases command
verifies and builds sequentially for rs/rust and rs/llvm. It compares both
hand and generated outputs with the pinned Node judge. The mutant command
uses rs/rust and the same oracle. `--seed` and `--random` change the generated
cases. Build files are temporary under `.scratch/`.

On a machine without a Lair checkout, place the pinned file at
`DIR/src/documents/docx.ts` and pass `--lair-copy DIR`. For a PC Linux run,
`DIR` must be inside the tree and not ignored (for example
`bench/l3/docxblocks/lairpin`), because the lane does not send ignored files.
Delete it afterwards. A local `_lair/` directory is also used when present.

The smoke command alternates hand/Pruv order each round on both back ends:
50,000 nodes for render and 4 MiB each for escape and decode. Measurements
are smoke only and owed to REMEAS-n. There is no performance gate.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 4.4-4.6 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | render_html L 50000 nodes | 0.814 (0.770-0.823) | at or under hand |
| rs/rust | escape_html M 4 MiB | 0.862 (0.837-0.869) | at or under hand |
| rs/rust | decode_entities M 4 MiB | 0.985 (0.963-1.026) | noise band (under median) |
| rs/llvm | render_html L 50000 nodes | 0.803 (0.799-0.853) | at or under hand |
| rs/llvm | escape_html M 4 MiB | 1.087 (1.070-1.092) | over hand in every run |
| rs/llvm | decode_entities M 4 MiB | 1.295 (1.281-1.297) | over hand in every run |
