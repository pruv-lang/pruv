# Canvas alpha band traversal (LMAP-AGS)

The pinned Lair helper reads one rectangle at a time and returns whether it sees a nonopaque pixel. Its caller uses the boolean to select PNG or JPEG. The host owns canvas creation, drawing, `getImageData`, and encoding. The traversal owns rectangle coordinates, alpha indexing, and early termination.

`hand/themealphaband.rs` borrows one band from a mutable provider. The borrow is tied to that provider call, so the provider can reuse storage on the next call. The scan starts at byte 3 and advances by 4, matching the AFA `themepixels` alpha predicate. For RGBA bytes, AFA's `!= 255` and the canvas helper's `< 255` are equivalent. The traversal allocates and copies nothing. It visits at most the supplied pixels, and readback needs at most `width * min(256, height) * 4` bytes of live band storage. The judge's request log is harness data.

## Judge

```sh
python3 -B bench/l3/themealphaband/run.py --lair-git /path/to/lair
python3 -B bench/l3/themealphaband/run.py --lair-copy /path/to/pinned/theme-image.ts
```

`--lair-copy` also accepts a source tree. The runner hashes the complete `src/renderer/theme-image.ts` blob at Lair `8dd71329923844de248a3b5fe9bb167ccb9ba07f` before extracting lines 18–27. It needs Node with `stripTypeScriptTypes` and Rust. It prints the temporary build path and removes it on exit.

Each lane synthesizes pixels only when asked for a band. The judge compares the boolean and every ordered `(left, top, width, rows)` request on 14 fixed and 20,000 seeded cases. Seed `0xa65b4a7d` is fixed. The provider flags every request after a band containing the first hit. Separate final-length, step, early-stop, and channel-index mutants run in each lane. The early-stop mutant must trigger the guard for the row 255 witness.

## Compiler boundary

The Pruv source files here are independent diagnostics. The complete traversal needs an effectful provider that can lend `ref [u8]` from its own state for one iteration.

| Reproducer | Boundary |
|---|---|
| `borrowed_slice_control.pruv` | R-6f-7 and R-6g-11 allow a view borrowed from an already provided byte slice. |
| `private_callback.pruv` | R-6y-2 permits private scalar closures with mutable captures. R-6y-7 limits ordinary closures to Rust. |
| `public_callback.pruv` | R-6y-3 specifies that a public entry cannot take a closure-kind parameter. |
| `callback_contract.pruv` | R-6y-5 treats each callback result as arbitrary and supplies no return-length contract. |
| `trusted_band.pruv` | R-6d-1 and R-6p-18 exclude a trusted byte view borrowed from an individual provider. |
| `host_bytes.pruv` | R-6p-19 supports trusted `ref str from(host)` only. |
| `mutable_trait.pruv` | R-6z-1 excludes `inout self` from trait signatures. |

R-6y-8 covers the opposite call direction: trusted Rust calling into Pruv through a capture-free callback whose result fits the trusted signature. The traversal requires Pruv to ask the host for the next borrowed band. The hand and JS judge is the available correctness comparison while that interface is unavailable. Generated backend timings require the complete traversal with the same provider shape.
