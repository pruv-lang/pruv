# Diff line count (LMAP-AHK)

This piece isolates `countLines` at lines 218–223 of the pinned Lair
`src/renderer/md-changes/code-diff.ts`. The caller at line 227 owns size
policy, highlighting and diff construction.

Both the Rust baseline and the Pruv reproduction take borrowed UTF-8 text and
return a native `usize`. The Rust baseline consumes borrowed lines in order
with `str::lines().count()`. Each LF completes a line. A nonempty suffix
without a final LF counts once. Bare CR, U+2028 and U+2029 are content. The
iterator may strip CR from CRLF slices, which leaves the count unchanged.
It makes one linear traversal with constant space, without copies or
allocations. The Pruv contract bounds the count by bytes and specifies empty
input and a single LF exactly.

Run `python3 bench/l3/difflinecount/run.py --lair /path/to/lair` from the Pruv
checkout. `--lair-copy` accepts a directory containing the source at its
original path. Both modes hash the complete source blob before extraction.
The judge compares 14 fixed witnesses and 20,000 seeded inputs. The original
TypeScript declaration runs after its type annotations are removed. Fixtures
and line protocol belong to the harness.

The verified Rust and LLVM backends both reject the exact
`text.lines().count()` expression with `type/unknown_method` at `lines`.
SPEC §6b and R-6q-4 describe borrowed text and supported iterator operations.
The generated-lane corpus and performance comparison are gated on this
missing operation. The existing public borrowed-length rule (LMAPAHA-G1)
is a separate boundary check to inspect once this entry lowers.
