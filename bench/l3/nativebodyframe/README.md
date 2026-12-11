# LMAP-AGU: native message body framing

The work is the pure `frameOf` function at Lair
`9a79dbfbcfb9570de932c12e48ba00f3c54ee009:src/desktop/browser/chrome/wire.ts:66–70`.
The judge hashes the complete source before executing the selected JS in both Git and
`--lair-copy` mode. Host code owns serialization, stream bookkeeping and socket writes.
The port takes the already encoded bytes and produces an independent owned frame.

## Shape and gap

Input is a borrowed byte slice with a length representable by the unsigned 32-bit
wire field. On the judged 64-bit host there is room for the four-byte prefix and
body in a single allocation. The hand function reserves this allocation once.
It appends the stack `u32::to_le_bytes()` and then the borrowed body, with one bulk
copy for each. There is no scan, input mutation or extra heap buffer. Time and newly
allocated space are linear in body length.

The preserved Pruv candidate uses the native `[u8]` buffer (owned result, corresponding
to `Vec<u8>` in Rust) and R-6g4-1/6/6a for reserve and bulk append. Its requirements
and postconditions describe the wire length bound, result length and suffix identity.
Both release emitters reject the stack header at `store_le(inout header, 0, len(body), 4)`
(`type/type_mismatch`, expected `[u8]`, found `[u8; 4]`). The word builtin expects
a mutable `[u8]`. R-6t-4d lends a fixed local to an eligible program function and
does not extend the builtin operand rule. R-6e-18's generic path is also unavailable
for byte elements: R-6p-3 rejects a direct `Vec<u8>` type argument. The fixed-header
and generic byte-vector probes in the runner show each diagnostic independently.

The input or hand function has not been reshaped. Neither verified generated lane
could run, so the structural gate remains open and no smoke was taken.

## Run

```sh
python3 bench/l3/nativebodyframe/run.py --pin-only
python3 bench/l3/nativebodyframe/run.py --lair-copy /path/to/pinned/lair
```

PC Linux release at the `bfe44b17` compiler tree: JS and independent hand Rust
matched on 20,007 complete frames (18,266,640 output bytes), with 20,000 seeded
cases from `0x41a6c728`. Seven fixed cases cover empty, binary, 255/256, 65535/65536
and sparse 16 MiB bodies. The judge independently reads the little-endian prefix
and compares every output byte. All three hand mutants were killed: big endian,
length plus four and the last byte omitted.
