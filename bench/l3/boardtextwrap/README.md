# Board text wrapping

LMAP-AIE covers `wrapLines` at `src/renderer/board-images.ts:127–138` and the call from `mergeCards` at line 180 of Lair `1f721b8cbb1aa173a92073f4153a8ff3426b502e`. The full source SHA-256 is `7ea9a9f40e1639146d7a214987e60e8522b324d7258079c3db83fe81959a3792`.

## Product boundary

`wrap_lines(&MetricsContext, &str, f64) -> Vec<String>` owns the wrapping policy. Every LF-delimited paragraph contributes a final line, including empty paragraphs. CR and other non-LF scalars remain in the output. The first scalar of a line is admitted without a measurement. Subsequent scalars are tested as part of the complete candidate. A width equal to the limit fits. The canvas context only reads the candidate to obtain its width. Font choice, canvas setup and drawing remain in `mergeCards`.

The input paragraphs are borrowed. Each line owns a mutable builder and a `usize` byte length records its pre-append end. The metric call borrows that builder as a complete candidate. If it overflows the width, truncation removes the last scalar in place, the vector takes ownership of the previous line, and a new builder starts with the last scalar. The fit path retains the same builder. The product never keeps a list of prefixes. With `n` input scalars and longest candidate length `L`, the loops visit each scalar once and use at most `n` measurements. Builder growth takes amortized linear work in the input bytes. The measured text totals at most `O(nL)` bytes, and the real cost of shaping that text belongs to the canvas. Only the judge records a copy of each query.

The Pruv target uses the LANG-39 single-character split loop, the R-6q-6 scalar iterator, and R-6g8-2b/2d in-place append and rollback. The entry checks non-emptiness as a postcondition. The judged input range extends to 4,096 UTF-8 bytes. The Rust host signature uses the concrete read-only metrics record with the R-6d-4 trusted wrapper. The two probes isolate its foreign boundary and the split iterator's nonempty-output proof. The known host string representation bound is tracked by LMAPAHA-G1.

## Judge

```sh
python3 bench/l3/boardtextwrap/run.py --lair /path/to/lair --pin-only
python3 bench/l3/boardtextwrap/run.py --lair-copy /path/to/pinned/copy --show-entries --probe-gaps
```

The runner verifies the complete blob before extracting the original function and stripping annotations. It checks 21 fixed fixtures and 20,000 xorshift32 fixtures with seed `0xa1e2026` using valid UTF-8 text. The synthetic width service includes the non-additive `AV` pair. Every complete ordered line array and trace of borrowed metric queries is compared. The oracle judge checks reconstruction paragraph by paragraph and kills the equal-width rejection, per-glyph measurement and dropped trailing paragraph mutants. Verified release Rust and LLVM use the same fixture payload whenever the exact entry compiles. A refused entry is printed and exits status 2 after both backends are attempted. The runner emits no timing or memory samples while native entry shape remains unmatched.

On the pinned PC Linux release compiler, hand Rust matched all 20,021
oracle rows. Both generated entries and the metrics-only probe reject the
public borrowed context with `type/public_interface`. R-6d-4 host records
are private in the parser, which also rejects a leading `pub`
(LMAPAHY-G1). Its separate LLVM host-record restriction is LMAPAHY-G5.
Both split-only probes reject the vector growth obligation
(`verify/call_requires`) and the nonempty postcondition (`verify/ensures`).
R-6q-4 lowers the split to a hidden cursor without an exposed split
progress fact for the vector length. The exact entry retains the borrowed
context, split and nonempty contract.
