# LMAP-AJI: SVG whitespace cursor

This piece ports the identical UTF-16 walk at lines 75 and 89 of Lair's
`src/desktop/theme/icon-import.ts`. The entry borrows the units and takes a
valid cursor, including end of input. It returns the first unconsumed index.
The attribute adapter computes `spaced = end > start` before replacing the
host cursor. The between-tags adapter uses only the returned index.

**Redesign.** The hand implementation uses a native `&[u16]`, a `usize`
cursor and a short-circuit loop. It loads the current unit once if the cursor
has not reached the end, then applies the regex's whitespace membership,
including line terminators and BOM. It advances exactly once when the unit
is a member. A run of length k takes k reads plus one when a delimiter
remains, with O(k+1) time, O(1) storage and no copies or allocations in the
core. The host retains declaration, comment, tag and attribute parsing,
semantic checks and result allocation. All selected whitespace behavior
is intentional; no differences from the pinned oracle are expected.

**Judge.** Run on Linux with the release compiler, Rust, LLVM and Node with
TypeScript (`GROK_TS_TRANSPILER` can point to the TypeScript package). Pass
`--lair /path/to/lair` for Git or `--lair-copy /path/to/pinned-tree` for a
copy of the five source files named in `run.py`. The runner authenticates
the full blobs by SHA-256. `--oracle-only` runs the JS assertions.
`--show-entries` prints generated wrapper and body shapes for comparison.

The judge uses the pinned walk for complete cursor/spacing results and
checks every UTF-16 unit independently against the extracted regular
expression. Seed `0xa711c0de` generates 20,000 mixed runs. The parser test
executes the real pinned parser and its dependencies on ten synthetic SVGs.
It then substitutes each lane's native answers at both cursor sites,
checking the exact call sequence and full parser results.
