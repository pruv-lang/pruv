# LMAP-QT: Claude connection framing

Ported from Lair `5f14b25b`, `src/backend/claude-connection.ts`: line framing (lines 281-305), message classification (306-329), control requests (330-343), MCP reply decision (349-369) and the connection reuse decision (146-148). The JSON object/text test on lines 29-32 stays in the host.

- `hand/claudeframe.rs` and `root.pruv` return the next LF position as `Option<usize>` and the control-branch decisions as enums. Hand Rust walks bytes as u8 / usize, never i64 (LMAPHE-S1).
- `harness.rs` keeps the tail of chunks that arrived in order and slices complete lines. It also checks the 8 MiB limit, read stop while closing, and the one-time last-line handling.
- `judge.mjs` pins the listed source line ranges by SHA-256 and runs them as is. It compares the classification observed on a fake sink, pending table and writer with the Rust result.
- `run.py` runs fixed-seed cases, mutants and a time / max-RSS smoke. LLVM linking uses `llvm_lto.bench_link_args`.

```sh
python3 bench/l3/claudeframe/run.py --only cases
python3 bench/l3/claudeframe/run.py --only mutants
python3 bench/l3/claudeframe/run.py --only perf --rounds 3
```

Needs Node (`stripTypeScriptTypes`), Rust and the Pruv compiler. `PRUVC_RS`, `RUSTC`, `CLANG` select executables. `--lair-copy DIR` takes a folder holding the pinned `claude-connection.ts` directly, or a copy with `src/backend`.

## Known differences

- KD-1. Input is limited to fully UTF-8 decoded chunks. In that range the newline and line limit are byte-based, and the request id limit of 200 counts UTF-16 code units like Lair.
- KD-2. The classification result carries the reply kind. JSON parsing, pending lookup, reply assembly with localized text, and child process / pipe lifetime stay in the host. The judge compares against the kind observed on the mock host.
