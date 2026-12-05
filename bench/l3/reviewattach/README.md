# Review comment reattachment

This benchmark ports the line matching and status transitions from Lair commit
`8bd72631`, `src/renderer/review-comments.ts` lines 114–159. The Pruv source and
manifest are in `root.pruv` and `pruv.json`. The matched Rust implementation is
in `hand/reviewattach.rs`. The Node judge checks a SHA-256 digest for each pinned
line, copies the excerpt into the temporary staging directory, and runs the
original functions after stripping TypeScript types. It supplies a small fake
store, scope lookup, removal function, and notification function. The port
takes comments already filtered by the host and returns actions for the host to
apply. File and scope lookup, persistent comment storage, and UI notification
remain host responsibilities.

## Entry conventions

- `line_spans(text, doc)` returns half-open UTF-8 byte spans. CRLF is one
  separator. Standalone CR and LF also split lines. Document mode drops one
  final empty span after a separator. Range mode keeps it. Empty input has one
  empty span in either mode.
- `context_of(n, from, to)` returns four zero-based slice offsets in before-start,
  before-end, after-start, after-end order. Use a nonnegative line count, a
  1-based `from`, and a nonnegative `to` within JavaScript's safe integer range.
- `find_unique(doc, text, before, after)` returns the 1-based match start.
  Zero represents either no match or multiple matches.
- `reattach` takes one text, one status, and two cumulative context-end
  offsets per comment. Each endpoint must be at least the preceding endpoint
  and at most the relevant flattened column length. Status codes are 0 saved,
  1 inserted, 2 resolved, and 3 lost. The output has four values per comment
  in `start, end, verified, action` order. Start and inclusive end are 1-based
  on a match. A miss yields zero start, end, and verification. Action codes
  are 0 keep status, 1 mark lost, 2 remove, and 3 restore to saved.
- The Pruv vector limit bounds document and range inputs to fewer than
  `2^40` bytes and the batch to at most `2^38` comments. The endpoint and status
  arrays must have the same length as the text column. A malformed cumulative
  endpoint or an oversized individual range in a batch yields an empty vector.

Both ports walk borrowed UTF-8 text and allocate span vectors rather than line
strings. The batch splits the document once and each comment text once. Rust
compares borrowed byte slices directly. Pruv uses
`string_eq(subview(a, x.lo, x.hi), subview(b, y.lo, y.hi))` with proved byte
ranges and character boundaries. The hand scanner indexes bytes with `usize`
and reads `u8` values. Pruv uses its signed index and text-byte representation.
The runner compares normalized executable source, including function order,
branches, loops, borrows, and allocation sites.

## Running

Use Python 3, Node.js 22.13 or later with `node:module.stripTypeScriptTypes`,
Rust, Clang, and an existing rs compiler. From the repository root:

```sh
export PRUVC_RS=/path/to/pruvc-rs/target/release/pruvc
python3 bench/l3/reviewattach/run.py --only cases
python3 bench/l3/reviewattach/run.py --only mutants
python3 bench/l3/reviewattach/run.py --only perf --rounds 4
```

Source retrieval defaults to `git show` in `~/Projects/lair`. Set
`LAIR_REPO` to use another checkout, or pass `--lair-copy /path/to/copy` with
the pinned file at `src/renderer/review-comments.ts` to run without a Lair
checkout. `--only judge` generates oracle cases and `--only hand` also checks
Rust. The default runs cases and mutants with proof checking enabled.
`--seed` and `--random` control generated cases. `--smoke` adds the two
performance cells. `--rounds` controls the number of samples per lane and cell.

The harness reports median nanoseconds and allocations per call for
`find-L` (many near matches) and `reattach-M` (a batch of 16 comments).
It compares output checksums across all timings. For the default seed the
oracle generates 279 cases. The mutation set covers CRLF handling, the document
trailing span, context clamping, duplicate matches, and resolved misses.
