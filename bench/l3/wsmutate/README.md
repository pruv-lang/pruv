# wsmutate

This benchmark ports the pure WebSocket-client decisions in Lair commit `dc75b4738` (`dc75b47387aa08588e86098859d61bbf3e1d59a4`). The entries compute the first wait, unknown timeout, partial-response stall timeout, and the mutation and long-wait flags. The host supplies the kind as `String(args[0]?.kind ?? '')` and supplies the decisions from `requestRaisedToChange` and `requestIsMutation`. WebSocket state, pending maps, timers, `shaKey`, error localization, i18n, and JSON frames stay on the host.

- `root.pruv` implements the decisions and `pruv.json` declares the package. `hand/wsmutate.rs` is the Rust reference.
- `gen_table.py` generates the receipt and long flags for all 309 request kinds in both implementations from the pinned policy table. Run it with `--check` to check the generated sections.
- `judge.mjs` reads the pinned source lines by line number, checks each range by sha256, and evaluates the exact Lair statements and policy object in a Node VM with two host verdict stubs.
- `harness.rs` handles case transport and smoke measurements. `run.py` builds and runs both backends and links LLVM via `tests/llvm_lto.py`.
- NOTES-GAPS.md (`pruv-internal/notes/bench/l3/wsmutate/NOTES-GAPS.md`) records the literal-match parser gap, the inherited JavaScript timeout values, and measured results.

Hand Rust `starts_with` wraps `str::starts_with`, whose byte comparison uses `u8` bytes and `usize` positions without widening to `i64` (LMAPHE-S1).

## Run

From the worktree root, use Node with `stripTypeScriptTypes`, Python 3.10 or later, Rust, Clang, and an rs compiler. The runner reads the pinned files with `git -C $LAIR_REPO show`. On a machine without the Lair repository, pass `--lair-copy DIR` with the three files of `SOURCES` in `run.py`.

```sh
python3 bench/l3/wsmutate/gen_table.py --check
python3 bench/l3/wsmutate/run.py cases
python3 bench/l3/wsmutate/run.py mutants
python3 bench/l3/wsmutate/run.py structure
python3 bench/l3/wsmutate/run.py perf --rounds 9
```

Set `PRUVC_RS` if the compiler is outside `pruvc-rs/target/release/pruvc`. Set `PRUV_LTO_CLANG` to the matching Clang when it is outside the default search paths. The smoke output reports median time, allocation count, peak heap and max RSS for hand and Pruv.
