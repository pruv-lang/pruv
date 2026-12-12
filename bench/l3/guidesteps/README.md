# Guide steps

Pure decisions from Lair commit `5f14b25b` in `src/renderer/guide-runner.ts` and `src/shared/guide-targets.ts`. The port covers the invalid-step limit, step count, record verdict, window overlap, and the requested inclusive center checks for view visibility.

- `hand/guidesteps.rs` is the Rust reference. `root.pruv` and `pruv.json` build the typed decision entries.
- `lair-lines.json` preserves the source lines. `judge.mjs` checks them against the supplied copy and executes the pinned code in an isolated Node VM. It also evaluates the center-in-window specification for `in_view`.
- `harness.rs` converts test packets into typed calls. `run.py` builds both backends, compares cases, runs source mutants, and measures perf smoke.

JSON parsing, array and object checks, key enumeration, DOM reads and walks, timers, run state, localization, and error rendering belong to the host. Pass `text_len` in UTF-16 units, which the cores compare as a `usize`. Rectangle right and bottom are computed as `left + width` and `top + height`. The fixture uses signed extents with those same getter expressions and binary64 operation order. The coverage and the difference from the pinned window predicate are recorded in NOTES-GAPS.md (`pruv-internal/notes/bench/l3/guidesteps/NOTES-GAPS.md`).

When hand Rust walks bytes it uses `u8` values and `usize` positions, never widening bytes to `i64` (LMAPHE-S1). These entries do not need a byte walk.

## Run

From the Pruv worktree root with Node providing `node:module.stripTypeScriptTypes`, Python 3, rustc, clang, and the rs compiler available. The compiler defaults to `pruvc-rs/target/release/pruvc`. Set `PRUVC_RS` to use an existing build. If omitted, `--lair-copy` defaults to the adjacent `_lair` directory. A supplied copy must contain the pinned files under `src/`.

```sh
python3 bench/l3/guidesteps/run.py cases --lair-copy bench/l3/guidesteps/_lair
python3 bench/l3/guidesteps/run.py mutants --lair-copy bench/l3/guidesteps/_lair
python3 bench/l3/guidesteps/run.py perf --rounds 7
```

The LLVM build uses the shared `tests/llvm_lto.py` linker helper. When LLVM rejects `f64` with LG-26, the runner reports the compiler diagnostic, builds the scalar entries, and checks geometry through the hand Rust reference.
