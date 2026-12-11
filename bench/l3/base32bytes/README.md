# LMAP-AHO Base32 bytes

`decode_base32` ports Lair's `decodeBase32` from
`1f721b8cbb1aa173a92073f4153a8ff3426b502e:src/desktop/browser/totp.ts`,
lines 20 and 49–63. The complete source blob has SHA-256
`4cbadba68da005e5a029851782dc51f89c49693d6049536c884c5d04d215d12a`.

The entry takes an immutable borrow of the producer's canonical ASCII spelling
with letters `A` through `Z` and digits `2` through `7`, from 16 through 206
symbols. The producer normalizes text,
checks its alphabet and accepts results of 10 through 128 bytes. The caller
at line 131 consumes the owned decoded buffer. Normalization, alphabet validation
at the producer, HMAC and time are outside this slice. The judge supplies
synthetic spellings at the same boundary and leaves the alphabet lookup inside
each implementation.

The bytes are the full octets of the concatenated five-bit symbols, most
significant bit first. Each spelling produces `floor(5 * len(input) / 8)`
bytes. All values of the last zero through seven bits are accepted and these
bits are discarded.

## Hand shape and proof

The hand entry borrows `&str`, reserves the exact output length with
`Vec::with_capacity`, and traverses `input.as_bytes()` once. A byte-range branch
maps letters and digits to five-bit values. The `u16` accumulator holds at
most seven residual bits at loop entry and twelve bits after the next symbol.
The loop emits at most one byte per symbol, then masks the remaining bits.
It returns the original owned vector. Time and result bytes are O(n).
Auxiliary space is constant.

The Pruv source has the same input and result ownership and one forward
traversal over a byte view (SPEC R-6b-6 and R-6q-2). An owned `[u8]` is the
native byte vector in SPEC §6b. An empty buffer plus `arr_reserve` and
`arr_push` expresses the same allocation and append policy with uninitialized
spare capacity. The entry requires the producer's domain and states the exact
output length. Its loop invariants express the number of emitted bytes, the
residual bit count and the bound on the residual value.

SPEC R-6p-1 and R-6p-20 exclude bit operators on `u16`. The main
source keeps the ordinary narrow accumulator, its shifts and its masks.
`repro/u16_shift.pruv` isolates the first shift on a bounded accumulator.
The differential judge attempts both verified backends and reports any blocked
column with its case count.

`repro/buffer_shape.pruv` isolates the byte borrow, exact capacity, append and
owned result so the lowering remains inspectable when the decoder is blocked.
SPEC §7 “Length bound at host boundaries” applies to the borrowed `str` even
with `--trust-callers` (LMAPAHA-G1). SPEC R-6g4-2a requires a separate
`2^40` length stop before every array append, additional to the ordinary
capacity path shared with `Vec::push`. For the decoder the output stays below
this stop. SPEC R-6p-11 preserves the two-field LLVM array result. Its wrapper
compares result length with capacity and conditionally normalizes the block to
length before transfer. For a successfully generated decoder, the exact
reservation and emission count would keep these equal. The probe exposes
these lowering differences independently of the narrow accumulator.

## Differential judge

Run from the repository root with a release `pruvc`, Node with
`stripTypeScriptTypes`, Rust and Clang. Set `PRUVC_RS` for an alternate
release compiler. Both source modes hash the full blob before reading the
alphabet and decoding function.

```sh
python3 bench/l3/base32bytes/run.py --oracle-only --lair /path/to/lair
python3 bench/l3/base32bytes/run.py --lair-copy /path/to/pinned/source --allow-known-gap --show-entries
```

The native harness passes an unchanged ASCII line to the decoder and serializes
its whole byte vector. The judge compares complete bytes and lengths for 470
fixed and 20,000 xorshift32 inputs (seed `0x32a401de`). The fixed cases include
every allowed length, both extreme symbols and both alternating orders at each
endpoint, paired spellings that differ only in the discarded bits, a known
ten-byte result and each symbol in each of the eight bit phases. The shortest
all-`A` case gives ten zero bytes and the shortest all-`7` case gives ten
`0xff` bytes.

The oracle mutation checks reverse each symbol's bit order, delay emission at
exactly eight bits and append a padded final byte. The fixed cases
`known-bytes`, `all-7-min` and `discarded-1-ones` detect them, respectively.
Dropping only the output mask is equivalent on this domain. The residual mask
keeps the pre-shift value below `2^(bits + 8)` at emission, so the shifted byte
is already in `0..=255`. The oracle's final buffer conversion also truncates
each element to a byte.

The structural comparison gates timing, allocation, peak heap and peak RSS.
`--allow-known-gap` accepts the specific `type/small_int_op` blocker only
after the standalone shift reproduces it. Other compilation failures and byte
mismatches remain errors. The option preserves proof checking for every program
the judge compiles.
