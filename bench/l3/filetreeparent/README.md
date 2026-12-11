# LMAP-AIH — file tree parent key

Return a borrowed prefix of a valid UTF-8 path up to its last ASCII slash.
A missing slash or a slash at byte zero yields an empty prefix. Earlier
slashes, literal backslashes, dot segments and Unicode bytes are preserved.
The host retains chain membership, cache invalidation, filesystem reads and
mutations, and UI state.

The original declaration comes from line 590 of
`src/renderer/files-panel.ts` at Lair
`1f721b8cbb1aa173a92073f4153a8ff3426b502e`. The judge checks the full blob
before extracting the declaration. It checks 19 fixed cases, kills four
mutants and generates 20,000 scalar-valid UTF-8 inputs with seed
`0x41A10019`. It and the native harness compare complete prefix bytes,
including NUL and line delimiters.

```sh
python3 bench/l3/filetreeparent/run.py --lair /path/to/lair --pin-only
python3 bench/l3/filetreeparent/run.py --lair-copy /path/to/pinned-tree --show-shape
```

The hand baseline performs one `rfind('/')` and slices the original input.
It takes time proportional to the bytes examined from the end, with constant
extra space and no allocations in the function. A byte equal to ASCII slash
is itself a UTF-8 boundary. Positions and the borrowed result use native Rust
types. The harness checks that the return pointer equals the source pointer,
including for empty results.

`root.pruv` retains the borrowed signature, optional reverse-search result,
and prefix contract. Both release compiler backends reject the reverse-search
method. `repro/reverse_search.pruv` isolates that failure. The separate
`repro/borrow_prefix.pruv` control proves prefix bounds, UTF-8 boundaries and
byte equality for a previously selected endpoint. The judge supplies that
endpoint in the control harness. The control exercises the generated public
boundaries and borrow provenance without supplying a search implementation.
Timing is gated on a working port with zero structural differences.
