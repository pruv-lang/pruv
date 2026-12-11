# Thumbnail dimensions

LMAP-AFY ports `encodedSize` from Lair `src/desktop/thumbnails.ts` lines 78–107 at
`fc7754176`. The runner verifies the whole source file before extraction. It uses
a Git object by default and accepts a source tree with `--lair-copy PATH`.

The entry borrows the original byte view and returns optional dimensions by
value. It keeps zero dimensions and the unsigned PNG range. Encoding, I/O and
the caller's zero-size policy are outside the cut. All formats use the original
length gates, including 25-byte VP8L and the inclusive nine-byte JPEG window.

## Structure

`encoded_size` has the same dispatch, tag masks, endian reads, JPEG loop and
early returns in hand Rust and Pruv. Both use stack values, borrow the input
throughout, and return a pair of `i64` fields with no heap allocation. The Pruv
entries enforce the representation length limit; the LLVM binding materializes
the option tag and payload in a stack out slot. These compiler-generated entry
operations are included in measured calls.

## Running

```sh
PRUVC_RS=/path/to/release/pruvc python3 bench/l3/thumbdimensions/run.py
PRUVC_RS=/path/to/release/pruvc python3 bench/l3/thumbdimensions/run.py --lair-copy /path/to/source-tree
```

Both compiled lanes run with proof checking. The judge compares exact numeric
fields or absence against pinned JavaScript. Each row includes a carrier buffer,
view offset and view length. The witnesses cover each format's shortest
accepted read, endian and ASCII masks, and JPEG segment boundaries. The
20,000 xorshift32 cases (seed `0x93ab3471`) mix noise, fixed-format headers and
valid or damaged JPEG chains. Named source mutations must each change a fixed
answer.

Add `--perf` on a quiet host to alternate hand and port entry calls for fixed
headers and long JPEG chains separately. Input decoding precedes the timed
loop. The runner reports median time per call, per-round allocations, peak heap
growth during calls, process max RSS and all round samples. The default is nine
rounds per backend and workload.
