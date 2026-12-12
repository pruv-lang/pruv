# Checkup descriptions

Pure text decisions from Lair commit `5f14b25b`, `src/renderer/migrate-checkup.ts`: `joinText` (102), `fileDesc` (112-129), `engineFirst` and `fileFirst` (303-313), `mcpOtherRow` (320-356, the brief said 322), `extKindText`, `extNames` and `extDesc` (366-420).

- `hand/checkupdesc.rs` is the Rust reference, in idiomatic shape: enums for kinds, structs, `Option` for the optional reason, `&str`, `usize`. `root.pruv` and `pruv.json` build the same entries.
- Hand Rust walks bytes as `u8`/`usize` and never widens them to `i64` (LMAPHE-S1). Text is built by `String`/`Vec<u8>` pushes, with a `1 << 30` byte cap that mirrors the Pruv `cap()` guard.
- Results are enums and structs (`FileDesc`, `OtherRow`, `ExtText`); texts are `String`. `ext_desc` returns parts as flat `Vec<i64>` rows in Pruv and `Vec<Part>` in hand; the harness decodes both to the same canonical text. See NOTES-GAPS.md (`pruv-internal/notes/bench/l3/checkupdesc/NOTES-GAPS.md`).
- `lair-lines.json` preserves the source lines (`judge.mjs` asserts them against the supplied copy and runs them in an isolated Node VM with a fake `t` that returns the key and its parameters). `harness.rs` decodes test packets and measures smoke. `run.py` builds both backends, compares cases, runs source mutants and measures perf smoke.

The host keeps: the i18n text behind each key, `ENGINE_LABELS`, `MCP_SOURCE_TOOLS`, DOM, buttons, events and IPC. Packets (hex strings, comma lists) exist only in the harness.

## Run

From the Pruv worktree root, with Node providing `node:module.stripTypeScriptTypes`, Python 3, rustc, clang and the rs compiler (`PRUVC_RS`). `--lair-copy` defaults to the adjacent `_lair` directory (untracked) and must contain `src/renderer/migrate-checkup.ts` at the pinned commit.

```sh
python3 bench/l3/checkupdesc/run.py cases --lair-copy bench/l3/checkupdesc/_lair
python3 bench/l3/checkupdesc/run.py mutants --lair-copy bench/l3/checkupdesc/_lair
python3 bench/l3/checkupdesc/run.py perf --rounds 7
python3 bench/l3/checkupdesc/run.py perf --alternate join_names --pairs 9
```

The LLVM build links through `tests/llvm_lto.py` `bench_link_args`.
