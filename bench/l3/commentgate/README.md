# LMAP-QU: comment gate

Ported from Lair `5f14b25b`, `src/backend/comments.ts`: the pure parts of comment request validation and access decisions.

- `hand/commentgate.rs` implements id/hash, length, actor, anchor, body, access and author decisions, path, page boundary and summary. Hand Rust walks bytes as u8 / usize, never i64 (LMAPHE-S1).
- `root.pruv` exposes id/hash, length, count range, body blank and length, write decision, author match, path, page boundary and anchor line normalization. The full actor/access, anchor and summary cells are HAND only (see GAPS).
- `judge.mjs` and `ranges.json` check each pinned source line and run the type-stripped code in Node. Store, redaction, UTF-16 truncation and the shared page helper are fixtures that supply fixed inputs.
- `harness.rs` converts JSON inputs and results at each language's call boundary. `run.py` generates Pruv code for both back ends and compares with Lair.

## Run

Needs Node 22.13+, Python 3, Rust/Cargo with `serde_json 1.0.154` in the cargo cache, and clang for rs/llvm linking. Without `PRUVC_RS` it uses `pruvc-rs/target/release/pruvc`. `--lair-copy DIR` reads `src/backend/comments.ts` under DIR.

```sh
python3 bench/l3/commentgate/run.py --only cases --lair-copy DIR
python3 bench/l3/commentgate/run.py --only mutants --lair-copy DIR
python3 bench/l3/commentgate/run.py --only perf --lair-copy DIR
```

Perf records per-call time and process max RSS for fixed cases. The actor cell is HAND only, and the tiny page cell is dominated by call cost (LMAPJE-P1 / LMAPJP-P1).

## Known differences and scope

- KD-1. A lone UTF-16 surrogate cannot be a Rust `str` and is outside the input domain. Valid strings are limited by UTF-16 units, and body blank follows the ECMAScript whitespace set.
- After renaming a document, calling the store transaction and recording a failure is host work.
- Summary takes timestamps, deleted flags and bodies as input and computes the newest time, the first live comment and the rendered comment count. Redaction and display truncation are applied by the host.
- Paging uses an already normalized offset, serialized size and accepted item count. The shared `pageOf` serialization budget and body shrinking are host scope.
