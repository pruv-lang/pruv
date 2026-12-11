# LMAP-AGJ access alphabet

The benchmark maps sixteen synthetic bytes into an owned ASCII string with the pinned Lair declaration. The input slice represents the bytes supplied by the host. The Pruv entry proves the result length and every output position against the literal alphabet and the corresponding input byte. The pinned JavaScript oracle requires one call to the injected source with size 16.

Run from the repository root with a release Pruv compiler, Node with `stripTypeScriptTypes`, Rust and Clang.

```sh
python3 bench/l3/accessalphabet/run.py --lair /path/to/lair
python3 bench/l3/accessalphabet/run.py --lair-copy /path/to/pinned-source-copy
```

Use `PRUVC_RS` for an alternate compiler path, `--oracle-only` for the pinned JavaScript fixture and mutant checks, or `--emit-dir /new/path` to retain the generated Rust, LLVM IR and host binding. The copy path preserves `src/remote/access-password.ts` and `src/remote/shared.ts`. Both modes verify each complete blob before extracting declarations. The fixtures have 4,101 fixed cases and 20,000 xorshift32 cases (seed `0xa81933f4`). The fixed sweep tests each of the 256 byte values in all sixteen positions.

## Structural comparison

Hand Rust borrows the input, requests its length as capacity, traverses its bytes in order once, performs one modulo and lookup for each byte, casts the selected ASCII byte to a character, and pushes into the same string. Both generated bodies borrow the input and retain that traversal and capacity policy. The Rust body returns an owned String. The LLVM binding adopts the returned buffer into a Rust String without copying, using the typed entry and owned descriptor from SPEC R-6p-13.

The Rust body widens iterator items to i64 under R-6q-2 and uses a proof-elided alphabet index check under R-6p-5e. The capacity helper retains range checks for the signed capacity under R-6g9-14 (direct hand allocation uses the native slice length). The ASCII cast and direct in-place Rust push match R-6p-5e and R-6g8-2b. The LLVM body retains capacity-range checks, per-append ASCII and maximum-length tests, and calls that drop the moved-from zero descriptor. It writes one ASCII byte and raises the length by one per append. Its growth branch is present and is untaken on the judged range because the initial capacity is 16. The allocation policy matches for every valid input, with one output buffer and no copies or intermediate collections.

Compile `repro_capacity_push.pruv` with either backend to isolate the capacity helper and ASCII append in a one-byte function, against the hand expression documented in that file. Compile `root.pruv` to inspect the original iterator and alphabet access. For Rust, inspect `pruv_g6_string_with_capacity` and `transform__pruv_body`. For LLVM, inspect the branches around `pruv_node_realloc_v1`, `icmp ult i8 ..., 128` and `icmp ule i64 ..., 1099511627772` inside `transform__pruv_body`. The structural differences apply across the full judged input range, so the benchmark does not time either backend.
