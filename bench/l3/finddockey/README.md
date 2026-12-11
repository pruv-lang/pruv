# Browser find document key

`doc_of` selects the borrowed prefix before the first literal ASCII `#`, or
the whole input if the delimiter is absent. The caller retains find storage,
lookup, expiry, loading checks, and invalidation. The key keeps the original
case, query, whitespace, percent encodings, and Unicode bytes. Empty keys are
valid. It does not parse URLs.

The pinned source is `src/renderer/browser-find.ts:83` at Lair commit
`1f721b8cbb1aa173a92073f4153a8ff3426b502e`. Both callers at lines 218
and 261 intentionally ignore fragment changes. This cut introduces no
semantic differences on scalar-valid UTF-8. JavaScript's isolated surrogate
code units are outside the native string domain.

The hand implementation does one character search and borrows the prefix.
The Pruv byte-search primitive yields the actual end position even on a miss
(R-6g5-3). The implementation uses that position directly to borrow the
prefix and returns an input-tied view (R-6f-7). Bounds, prefix byte equality,
and the first-delimiter rule are expressible as postconditions. Both shapes
are O(bytes examined) and O(1) auxiliary space. The core has no allocation
or buffer copy. The UTF-8 check at the cut is a proof obligation.

Run the pin check and judge with:

```sh
python3 bench/l3/finddockey/run.py --lair /path/to/lair --pin-only
python3 bench/l3/finddockey/run.py --lair-copy /path/to/pinned-tree --show-entries
```

The judge hashes the complete source blob before extracting the original JS
declaration. It compares full output bytes and in-process pointer identity
in the hand Rust, verified release Rust, and verified release LLVM lanes.
The dataset has 17 fixed cases, including long miss and early-hit strings,
and 20,000 seeded synthetic cases using xorshift32 seed `0xa1f44b6e`. The
fixed set distinguishes last-delimiter search, query removal, percent
decoding, and discarded no-match input. Fixture encoding and decoding live
only in the harness. Performance measurement requires zero structural
differences, including the known LMAPAHA-G1 public-entry length guard.

The LLVM entry uses the R-6f-7 borrowed-view out slot, which carries the
pointer and length without allocating. Its generated Rust binding
reconstructs nonempty views from the returned pointer, but substitutes the
static empty string for zero length. For a leading fragment delimiter this
preserves the key bytes and loses the source address. The judge counts and
discloses these mismatches separately from key equality and still requires
source aliases for all nonempty LLVM keys and all hand and Rust keys.

The pinned complete source SHA-256 is
`0c1b2b29d22192ed955904905581904191ac0cd447fed0cd9c0ade927ab87055`.
PC Linux release runs matched the oracle's 20,017 keys in each native lane.
Hand and verified Rust preserved all source addresses. LLVM preserved
16,883 and substituted the static empty result in 3,134 cases. Its first
address mismatch was fixture 2, the leading fragment `#a`.
