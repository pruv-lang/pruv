# Evidence citation grammar

Shadow of Lair `83dad069e`, `src/shared/evidence.ts`. The five public functions implement
`parseCiteKey`, `citeKey`, `excludedRanges`, `findCitations` and `uniqueCitations`.
The scanners in `hand.rs` and `root.pruv` implement GROUP and ONE directly.
No regular expression engine, external function or trusted transformation is used.

## Reproduce

From the Pruv checkout with Python 3, Node 26, rustc, clang 22 and the release compiler available, run

```sh
python3 bench/l3/evidence/run.py --lair "$HOME/Projects/lair" --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --smoke
```

Omit `--smoke` for correctness only. `CLANG` overrides clang. The runner checks source
structure, archives the pinned TS file into a temporary directory in ignored `work/`,
strips types using Node, and emits verified Rust and LLVM together with
`--emit rs --also-llvm`. It links three single-file harnesses in sequence.
The harness only decodes fixtures, calls the API, serializes fields and measures time.

Expected SHA-256 for **12,250** rows in each of TS, hand Rust, Pruv Rust and Pruv LLVM is
`9adc0f6a453f572fe78ccc3d8548fbe93682b596551e7c19be325cf2d90b0ccd`.
The driver checks each row's SHA-256 and exact stream equality. Each row calls all five
functions (61,250 calls per lane). The corpus produces 819 parsed keys, 9,655 excluded
ranges, 18,637 matches and 13,700 first occurrences summed across rows.

## Domain and semantics

- Input is borrowed UTF-8 `str`. Answer functions accept up to 1 GiB of text.
  Unpaired JS surrogates are outside the domain. Key formatting covers signed safe
  integer fields. The reference has no persisted schema or migration. Cases supply
  both fields of each CiteRef and compare every output field, including absent keys,
  empty lists, individual references and groups.
- A pair has an uppercase S and two runs of one to six ASCII digits separated by a
  hyphen. A seventh digit invalidates the group. Zero values pass the syntax scan
  but are omitted from hits. Leading zeros are decimal. Key parsing trims the
  ECMAScript whitespace set. Dedupe preserves first appearance with an injective
  set key `s * 1000000 + c` over the proven interval 1 through 999999.
- Fences open after at most three spaces. The closing run must use the same mark,
  be at least as long and have only whitespace after it. Unclosed fences reach EOF.
  Inline code pairs exact backtick widths, including across lines. Markdown images
  and links use the first closing bracket and first closing parenthesis on a line.
  A bare URL has no special treatment. An excluded start suppresses a link even
  when the link extends beyond that span. Overlapping ranges stay separate.
- Scanning, sorting and overlap checks use byte offsets. Only public span and hit
  outputs count UTF-16 units. A cursor counts the intervening slice, including two
  units per supplementary scalar. The range cursor retains the previous start
  because overlapping ranges can have decreasing ends. Group members share both
  offsets, with an exclusive end.
- Fixtures include Korean, emoji and combining marks, CRLF, malformed links, images,
  mixed fences, indentation, unequal tick runs, duplicates, every JS whitespace
  character, excluded lookalikes, runs of 10,000 digits, 2,048 group members,
  a 500,000-byte prefix and 6,000 seeded mixtures. No known output differences
  within the tested domain.

## Structure review

Six equal records (CiteRef, CiteMatch, Span, Number, Pair, Cursor). All text arguments
borrow. Scalars, records and options are values. Each row has zero differences in
types, ownership, loops and allocation sites. The driver checks field and signature
shapes and operation counts as a regression guard. The table records the manual review.
Loop counts exclude library internals.

| Function | Result / ownership | Loops | Direct storage and growth |
| --- | --- | ---: | --- |
| space_at | usize | 0 | none |
| trim_start | usize | 1 | none |
| digits | Number | 1 | none |
| pair_at | Option of Pair | 0 | none |
| parse_cite_key | Option of CiteRef | 0 | none |
| cite_key | owned String | 0 | capacity 16, append both integers in place |
| run_end | usize | 1 | none |
| fences | owned Vec of Span | 3 | new vector, close and EOF pushes |
| find_close | optional usize | 1 | none |
| advance | borrowed span slice to usize | 1 | none |
| inline_code | mutable span vector | 1 | push into caller vector |
| links | mutable span vector | 3 | push into caller vector |
| byte_ranges | owned Vec of Span | 0 | stable sort on the fence vector, library scratch |
| position | Cursor | 0 | borrowed slice, UTF-16 count |
| excluded_ranges | owned Vec of Span | 1 | overwrite byte spans in place |
| group_end | optional usize | 1 | none |
| find_citations | owned Vec of CiteMatch | 2 | new hit vector, push after full validation |
| unique_citations | owned Vec of CiteRef | 1 | insert into HashSet of i64, push into new vector |

The comparator uses Rust Ordering and Pruv's signed comparator convention. Checked
slicing corresponds to the explicit bounds and UTF-8 boundary guards. The generated
Rust output uses standard vector and set operations. LLVM uses the compiler runtime.

**Smoke, loaded** runs only after both gates pass. Ten alternating pairs per backend
measure 30,000 calls per key operation and 200 per answer operation inside the harness.
The reported median is the paired time ratio to hand Rust. Only ratios at least 1.5
are flagged. This is a brief regression screen under concurrent load.
