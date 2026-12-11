# LMAP-AIY Recording tray dot

The Lair oracle is `a72d4253d93aaa32c1b320870041bf4ed9f6e91c:src/desktop/board-recording.ts`,
lines 101–115 and the `new Tray(recordDotImage())` call. Both oracle modes
verify whole-file SHA-256
`4a55d88f13ec31c06674120bf28896270e9fce26299fb54c71229bbecd33ad84`
before extracting the function and call.

The kernel builds one fresh 4096-byte bitmap. Row-major usize loops visit
1024 pixel centers and write four BGRA bytes at each center at distance
at most 13 from (16, 16). Other bytes remain zero. Electron owns native
image creation at 32 × 32 and scale factor 2, and tray construction.

```sh
python3 -B bench/l3/recorddot/run.py --lair-git /path/to/lair
python3 -B bench/l3/recorddot/run.py --lair-copy /path/to/pinned/board-recording.ts --show-shape
```

The runner uses the release compiler, Node with type stripping, rustc
and Clang. The independent doubled-integer classifier checks every byte
and the wrapper options. The sole input tuple is exhausted once, then
seed `0x32a1d07` chooses 20,000 byte offsets in observation order. Every
257th observation mutates a live buffer and compares a new result.
The judge kills a channel swap, integer-centered rasterization and a
one-pixel radius increase at offsets 432, 432 and 304 respectively.

Hand Rust and Pruv allocate one zeroed owned byte vector and keep the
same nested loops, floating-point operation order, skip branch and four
stores. The verifier proves output length and all store bounds. Generated
Rust routes allocation and store operands through the i64 array interface
(SPEC §6b and R-6p-5a), then emits `vec!` and proven unchecked stores.
LLVM lowers the zero-filled allocation and returns through the legacy
two-field byte-array ABI (R-6p-11). The emitted wrapper includes a capacity
normalization path and the binding reconstructs the Rust vector from
raw parts. Timing is gated on those structural differences.
