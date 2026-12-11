# Mask row byte offset

Lair `a72d4253d93aaa32c1b320870041bf4ed9f6e91c`,
`src/desktop/browser/capture.ts:113–131`. The hand and Pruv leaves each
compute `(y * width + edge) * 4` on three `usize` positions. The exact
result must fit `usize`. The exclusive right edge may equal the width.
The leaf takes constant time and space and never touches the bitmap.

`maskByteOffset` checks the JavaScript numeric domain before calling the
leaf once for each endpoint. Out-of-domain operands or rounded results
use the original expression. The host keeps scale selection, clipping,
row traversal, Buffer fills and image construction. The judge injects
the adapter into the pinned function and replays each lane's endpoint
results. It compares all returned bytes, fill intervals, image options
and errors. It also checks wide integer results beyond the image domain.

Run with a release Pruv compiler, Node.js 22.13+, Python 3, Rust and
Clang. The source file is read from `LAIR_REPO` (default `~/Projects/lair`)
or from the indicated pinned copy. The judge hashes the entire blob
before extracting the function.

```sh
python3 bench/l3/maskrowoffset/run.py --lair-copy /path/to/pinned/tree --show-shape
python3 bench/l3/maskrowoffset/run.py --lair-copy /path/to/pinned/tree --bench 5
```

The build verifies the contract. `--trust-callers` omits the repeated
entry check because the adapter establishes the precondition.
Use the smoke command after comparing the generated functions with hand
Rust. Timing uses prepared endpoint tuples, consumes every result and
excludes image copying, parsing and fixture allocation. The heap counts
are scoped to the timed core and RSS is the process high-water mark.
