# QR bitmap conversion (LMAP-AHE)

Lair's `src/desktop/browser/qr-read.ts` at
`f6ea7f964f9a016a39715027a4406d667bcb9eba` supplies the oracle.
Both oracle modes hash the complete source before extracting the resize
limit at line 29 and the guarded conversion at lines 106–116. The host
owns the empty-image check, resizing, dimension and short-buffer rejection,
and dispatch to the decoder.

The hand Rust converter borrows the BGRA input and accepts positive `usize`
dimensions with long side at most 1600. The input must contain at least
`width * height * 4` bytes. It reserves one owned byte buffer, borrows only
the exact input prefix, and iterates borrowed four-byte groups. Each group
appends one RGBA pixel. For output position `4*i+c`, the input channel for
`c = 0,1,2,3` is respectively `2,1,0,3`. The output length is exactly
`width * height * 4`. The source stays intact. The scan and output storage
are linear in the pixel count. Auxiliary space is constant.

The proof-checked conversion is blocked by the unavailable
`chunks_exact(4)` slice iterator. R-6q-3/4 admit only the listed slice
iteration forms. The focused rejection in `repro/chunks_exact.pruv`
keeps the grouped traversal visible. The separate `borrow_length` probe
isolates the §7 mandatory (2^40) length check at a native byte-slice
entry. The hand shape remains the comparison baseline.

Run `python3 bench/l3/qrbitmap/run.py` with a release Pruv compiler, Node
and rustc. Set `LAIR_REPO` for a different checkout or supply the full source
under `--lair-copy`. The runner compares every output byte in the JS and
hand Rust lanes, checks caller rejection for a short buffer and zero
dimensions, and reproduces the compiler gaps on both backends. It covers
asymmetric channels, transparent pixels, unlike rows, a surplus tail
and the largest allowed dimensions. The generated conversion lanes and
timing stay gated on the blocked Rust shape.
