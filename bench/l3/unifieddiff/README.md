# Unified diff summaries

Shadow port of the complete `src/backend/unified-diff.ts` at Lair
`83dad069e3e24d5f852730adfaa91eec2cee399d`. Both exports and the private
prefix rule run in Pruv. The source of `FileChangeSummary` is
`src/shared/turn-parts.ts`. No Lair checkout changes or npm packages are needed.

## Run

From this directory, use Python 3, Node with `stripTypeScriptTypes`, rustc,
LLVM 22 clang and a verified release build of pruvc.

```sh
PRUVC=/absolute/path/to/pruvc LAIR_REPO=/absolute/path/to/lair python3 run.py --smoke
```

Omit `--smoke` for correctness alone. The defaults use this checkout's
`pruvc-rs/target/release/pruvc` and `~/Projects/lair`. Set `CLANG` to override
the clang executable. The runner stages the pinned archive under ignored
`work/`, checks the original TS hash, strips types and runs the module under
Node. It verifies `root.pruv` with `--emit rs --also-llvm` and links the
same `harness.rs` separately with hand Rust, emitted Rust and LLVM.

Each lane must match all **4,776** individual SHA-256 hashes and the full
newline-terminated stream, SHA-256
`4840638c2fccfc6934dab3072d849b7dc49eb48f3a1557e516e82957f5e084d7`.
Every result encodes the number of changes, then each path (hex UTF-8),
kind, added and removed count in order. Summaries also encode dropped.

| Entry | Cases | Synthetic coverage |
| --- | ---: | --- |
| summarize_diff | 558 | 62 fixtures at 9 limits including omitted, zero, negative and bounds. Git and bare file headers, orphan hunks, rename pairing, copy, mode, binary, additions, deletions, repeated files, whitespace, escapes, Korean, emoji, CRLF, timestamps, huge counts, missing newline markers and header-looking content |
| summarize_diff | 3,000 | Seeded mixtures, including broken headers and incomplete hunks |
| summarize_diff | 8 | 12,000 files at five limits, 100,000 body lines, a 2 MiB line and a 65,536-scalar path |
| with_patch_paths | 8 | Empty lists, duplicate candidates, stable ties, overlapping suffixes, root preference, Windows separators and absolute paths |
| with_patch_paths | 1,200 | Seeded full-field changes and candidates with a synthetic root set |
| with_patch_paths | 2 | Long Korean path and 500 changes with 500 candidates |

## Boundary and semantics

* `summarize_diff(diff, limit)` returns `Summary { changes, dropped }`.
  Pass 100 for the JS default. Input is valid UTF-8, at most 2^30 bytes,
  with an integer limit in [-2^30, 2^30]. Negative limits preserve both
  JS slice-from-end and the separate dropped formula. Only positive
  remaining hunk counts matter. Counts above 2^53 saturate there because
  no in-domain input has enough lines to exhaust them.
* Section parsing uses byte offsets into the original diff. One section
  lives on the stack. A borrowed-key hash map gives first-seen order via
  output indices and counts distinct paths even past the limit. All
  dropped paths share the out-of-range index at a nonnegative cap.
  Only retained paths become strings. A negative cap requires the total
  before truncation, so that case builds the full output first.
* As in Lair, quotes and escapes are literal. A git header containing
  whitespace inside a quoted name fails the two-token match. A following
  file pair or rename can still supply its path. Binary, copy and mode
  lines have no separate kind. Unnamed entries and /dev/null are skipped.
  Legacy forms are plain diff text without git headers or without a file
  pair. The change schema has four required fields and no optional fields.
* `with_patch_paths` consumes the change vector and replaces matched paths
  in place. Candidate spelling is preserved. Stable descending UTF-16
  lengths determine priority. Separator normalization is a byte comparison.
  Root membership is pure input data, so looking up even the first match
  and stopping at the first root yields the same choice as collecting ties.
  The fallback is the first unused match. Each input list has fewer than
  2^30 items. There is no callback or filesystem access in product code.
* Product boundary is 605 Pruv lines and zero trusted host lines.
  Hand Rust is a separate reference. The test harness only marshals
  inputs and outputs and measures calls. LLVM uses the generated binding
  for borrowed string vectors. No TS decisions enter product inputs.

## Structure review

The seven types are Kind, FileChange, Summary, Hunk, Span, Section and
Rank. The runner compares their members and counts loops, pushes,
reservations, string copies, sorts, table construction and insertions
per function. The review below also covers ownership and access shape.
Loop syntax, proof guards and generated ABI wrappers are excluded.
The hunk and path primitives build on `../unidiff` and the Unicode
whitespace readers on `../narration`.

| Functions | Hand Rust and Pruv | Diff |
| --- | --- | ---: |
| space_at, space_before | Borrowed UTF-8, scalar whitespace width, no allocation | 0 |
| trim_start, trim_end | Forward or reverse index loop over borrowed text | 0 |
| part, text | Borrowed slice from bounds or Span | 0 |
| has_at, line_end | Byte prefix comparison or newline search | 0 |
| tab_cut | Two byte scans bounded by the line, JS dot terminators | 0 |
| git_second | Two non-whitespace scans, optional offset | 0 |
| digits_end, count | Digit scan or capped integer accumulation | 0 |
| hunk_at | Optional Hunk with two counts, no collection | 0 |
| trimmed, strip_prefix, names | Stack spans, optional old name, borrowed comparisons | 0 |
| section | One line loop, stack counters, path ranges and cursor returned as Section | 0 |
| summarize_diff | One section loop, borrowed path table, mutable output vector, path copy at first retained occurrence | 0 |
| utf16_len, contains | Byte scan or borrowed string list scan | 0 |
| first_positions | One scan, borrowed-key set and vector of first indices | 0 |
| descending, slash | Scalar key or byte mapping, no allocation | 0 |
| suffix_match, choose | Borrowed suffix scan or candidate scan, optional index | 0 |
| with_patch_paths | Moved vector, borrowed lists, used flags and ranks reserved once each, stable sort, one copy per replacement | 0 |

Smoke runs only after structure review and hash agreement. Ten alternating
pairs per backend time the 12,000-file default limit and the long hunk
(five calls each), plus 500 path matches (ten calls). Setup, decoding and
encoding are outside timing. Ratios are paired medians against hand Rust.

### Smoke, loaded

Mac arm64, rustc 1.99.1, clang 22.1.8 and Node 26.4.0. Other tests were
running. These are in-process observations, not a release performance gate.

| Fixture | Rust / hand | LLVM / hand |
| --- | ---: | ---: |
| Files | 0.681x | 0.741x |
| Hunk | 0.707x | 0.768x |
| Patch | 0.903x | 0.963x |

No cell reached the 1.5x reporting threshold. No known in-domain output
differences or blocked functions.
