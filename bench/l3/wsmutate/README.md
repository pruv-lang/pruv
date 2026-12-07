# wsmutate

This benchmark ports the pure WebSocket-client decisions in Lair commit `5f14b25b`. The entries compute the first wait, unknown timeout, partial-response stall timeout, and the mutation and long-wait flags. The host supplies the kind as `String(args[0]?.kind ?? '')` and supplies the decisions from `requestRaisedToChange` and `requestIsMutation`. WebSocket state, pending maps, timers, `shaKey`, error localization, i18n, and JSON frames stay on the host.

- `root.pruv` implements the decisions and `pruv.json` declares the package. `hand/wsmutate.rs` is the Rust reference.
- `gen_table.py` generates the receipt and long flags for all 310 request kinds in both implementations from the pinned policy table. Run it with `--check` to check the generated sections.
- `lair-lines.json` pins the selected source lines. `judge.mjs` checks them against the copy and evaluates the exact Lair statements and policy object in a Node VM with two host verdict stubs.
- `harness.rs` handles case transport and smoke measurements. `run.py` builds and runs both backends and links LLVM via `tests/llvm_lto.py`.
- [NOTES-GAPS.md](NOTES-GAPS.md) records the literal-match parser gap, the inherited JavaScript timeout values, and measured results.

Hand Rust uses `str::starts_with`, whose byte comparison uses `u8` bytes and `usize` positions without widening to `i64` (LMAPHE-S1).

## Run

From the worktree root, use Node with `stripTypeScriptTypes`, Python 3.10 or later, Rust, Clang, and an rs compiler. The runner defaults to the staged `_lair` directory. Use `--lair-copy` to point at another directory containing the two pinned files under `src/`.

```sh
python3 bench/l3/wsmutate/gen_table.py --check
python3 bench/l3/wsmutate/run.py cases --lair-copy bench/l3/wsmutate/_lair
python3 bench/l3/wsmutate/run.py mutants --lair-copy bench/l3/wsmutate/_lair
python3 bench/l3/wsmutate/run.py perf --rounds 5
```

Set `PRUVC_RS` if the compiler is outside `pruvc-rs/target/release/pruvc`. Set `PRUV_LTO_CLANG` to the matching Clang when it is outside the default search paths. The smoke output reports Pruv/hand ratios for median time and median allocation count. A memory ratio of `1.000000x (0/0)` means both lanes made zero measured allocations.
