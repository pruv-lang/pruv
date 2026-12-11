# Bookmark star URL recognition (LMAP-ALQ)

`web_url` tests the borrowed UTF-8 string for the case-sensitive prefixes
`http://` and `https://`. Each call compares at most 15 bytes across both
prefixes and allocates nothing. Bare schemes with the slashes are eligible.
The renderer retains bookmark availability and lookup, view-only checks,
button painting, tab and title capture, storage, and the editing bubble.

Run `python3 bench/l3/bookmarkstarurl/run.py --lair <lair-checkout>` to verify
the full source blob and compare hand Rust plus verified Rust and LLVM with
the original. On a host without the oracle checkout, use `--lair-copy <dir>`
with the original source at `src/renderer/browser-star.ts` under that directory.
The judge replays both original callers with each lane's predicate and compares
the return and host events. It includes all strict prefix truncations, tab
changes across asynchronous storage, availability, and existing bookmarks.
The seeded suite uses 20,000 cases with seed `0xa1b00c47`. Six mutations exercise
the scheme checks and both caller guards.

Use `--show-entries` to inspect generated entry shape. Use
`--smoke-after-shape` on Linux only after all three lanes have matching shape.
The measured section tests prepared borrowed strings, apart from host replay.
