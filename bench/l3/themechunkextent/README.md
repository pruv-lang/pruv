# Theme asset chunk extent (LMAP-AJY)

Lair oracle `a72d4253d93aaa32c1b320870041bf4ed9f6e91c`,
`src/host/theme-assets.ts:188–201`. Full SHA-256:
`4454e110be2edf4abf717ab05e51ca1cedc9188fd4adcdc77882f9c35df406fe`.

`chunk_len(total, offset)` takes two native positions with `offset <= total`.
It subtracts once and caps the remainder at 1 MiB. The two postconditions
cover both sides of the cap, including a successful empty chunk at EOF.
This scalar leaf is O(1) with no allocations or copies. The host retains
the staged lookup and error precedence, offset validation, byte-offset view,
base64 encoding, and optional name. There are no intentional behavior changes.

The hand and Pruv bodies have the same types, subtraction and selection.
The checked Rust and LLVM entries add a runtime `offset <= total` guard
before the body. Hand Rust uses the caller's validation. This difference
gates timing and memory smoke for the checked entries.

Run `python3 -B bench/l3/themechunkextent/run.py --show-entries` with the
release compiler, Node.js 26, Rust and Clang. Use `--lair-copy <pinned-tree>`
for an exported Lair source tree or `--pin-only` for just the blob check.
The judge calls the pinned `createThemeAssets` with real synthetic staged
files and deterministic IDs and time. Its file adapter forces nonzero
backing offsets. It judges full responses, all transferred bytes, successful
empty EOF results, and kind, session, expiration and release precedence.
Seed 29301 gives 20,000 tail-view reads on prepared fixtures in addition
to the fixed cap and offset matrix.
