# LMAP-SL — Lair mentions and notepad helpers

Pure port of renderer helpers at Lair commit `6e0d8b40`. The mention entries find the context at the caret, format file and MCP mentions, and report MCP login status. The notepad entries produce titles, classify error markers, compute dirty and unsaved flags, build tab rows, and select tabs for closing.

| File | Role |
| --- | --- |
| `hand/mentionnote.rs` | Hand Rust reference |
| `root.pruv`, `pruv.json` | Pruv implementation, contracts and manifest |
| `judge.mjs`, `run.py` | Pinned Node oracle, cases, builds, mutants and smoke |
| `harness.rs` | Hex wire protocol, typed lane adapters and allocator measurements |
| `NOTES.draft.md` | Redesign, behavior classification, off-gate cells and gaps |

## Run

From the repository root, use Node 26, Python 3, Rust, Clang, and a built Rust Pruv compiler. The runner uses the shared compiler setup. Set `PRUVC_RS` to override the compiler path.

```sh
python3 bench/l3/mentionnote/run.py --only cases --lair-copy bench/l3/mentionnote/.lair
python3 bench/l3/mentionnote/run.py --only cases --seed 7 --random 10000
python3 bench/l3/mentionnote/run.py --only mutants --lair-copy bench/l3/mentionnote/.lair
python3 bench/l3/mentionnote/run.py --smoke --k 3
```

Without `--lair-copy`, case and mutant modes use `git show` from `~/Projects/lair` or `LAIR_REPO`. With no mode flag the runner executes cases, mutants and perf. `--only perf` also runs the smoke cells. `--rounds` sets samples per process. `--mutant NAME` selects mutations. Generated sources, executables and caches go into a temporary directory inside the benchmark.

The runner verifies the starting line and full-range SHA-256 of each judged source fragment. Node executes the fragments with renderer stubs and emits Lair and ASCII-spec answers separated by a tab. The hand, rs/rust and rs/llvm lanes compare against the spec on tagged KD-1 cases and against the common answer elsewhere. Each mutant must produce a case mismatch or a proof rejection.

## Port and known differences

- **KD-1**. The port uses only ASCII whitespace, including vertical tab and form feed. Lair’s JavaScript regexes and `trimEnd()` use ECMAScript Unicode whitespace. Pins include U+00A0 and U+3000. A backslash in a quoted context still observes JavaScript dot’s line terminators when pairing with the next character.
- **KD-2**. The caret and context offset are UTF-8 byte offsets in the harness and ports. Node converts to and from the Lair UTF-16 indices. Compared outputs agree after conversion.
- Hand walks `u8`/`usize`, never widened to `i64`. Pruv uses byte reads and signed indices. The harness converts `Context.at` and `ClosePick.gone` at the boundary. Titles count Unicode scalar values.
- Tab titles and document state come from the host. Closing checks the keys for tabs with documents, with one document identity per key. The host retains JSON parsing, UI, ranking, timers, persistence maps and the asynchronous close loop.

## Performance

Smoke alternates three separate lane processes across repetitions. It reports median wall time, Rust allocator calls including reallocations, peak incremental live heap per round, and maximum process RSS. RSS comes from `/usr/bin/time -v` on Linux and a fresh `getrusage` parent on macOS. LLVM links through `llvm_lto.bench_link_args`. The host constructs inputs before timing, including typed LLVM tab descriptors. The rs/llvm `tab_rows` and `close_pick` cells report ratios off-gate.
- Hand Rust walks u8/usize bytes and does not widen to i64.
