# mcpin

This benchmark ports the schemas and all 20 readers in `MCP_INPUTS` from
Lair commit `8bd72631`, `src/backend/inputs/mcp.ts`. The Rust and Pruv
ports use the same branch order and byte walks. The identifier and UTF-16
helpers come from [viewinput](../viewinput/). The shared Pruv bodies are
copied verbatim, with contracts added to the three scalar exports. The hand
port walks bytes as `u8` with `usize` indexes (LMAPHE-S1).

- `hand/mcpin.rs` and `root.pruv` contain the predicates and verdicts.
  Code 0 is an absent result. Code 1 selects the first shape and code 2
  selects the alternate shape for `mcp-mentionable` and `issue-source-save`.
  The `keep` bitmask uses 1 for limit, 2 for change, 4 for language, 8 for
  email, 16 for mode, 32 for projectId, 64 for defaultPolicy, and 128 for
  tool. Policy is absent if neither 256 nor 512 is set, null at 256, and a
  string at 512.
- The host reads types and reconstructs the original returned fields.
  Optional arguments use 0 for undefined, 1 for a matching type or
  host-validated value, and 2 for an invalid type or value. Nullable
  policy uses 0 for undefined, 1 for null, 2 for a string, and 3 for
  any other type. Booleans such as `enabled` and `off` in verdict
  inputs are type facts. Engine, mode and plain object validity also come
  from the host. A non-string maps to an empty string when the rule
  already rejects empty strings.
- For import keys the host distinguishes arrays and rejects present
  non-strings. It passes the original array length and only present
  strings to `import_keys_ok`. The Node judge checks the preserved
  sparse-array behavior (KD), including all-hole arrays, present
  undefined, and trailing holes. No other known differences. Lone
  surrogates become U+FFFD on the Rust wire, which preserves both
  UTF-16 length and identifier acceptance. Returned objects use the
  original JavaScript values.
- `judge.mjs` checks every line against `pinned-mcp.ts.txt` and runs the
  schemas and readers with a small Valibot stand-in. The judge compares
  entire returned objects using Node's `isDeepStrictEqual`.
  `run.py` and `harness.rs` drive the judge, mutations and alternating
  timing rounds.

Run from the repository root with Node, Rust, Clang for LLVM, and a built
`pruvc` (set `PRUVC_RS` when needed).

```sh
python3 bench/l3/mcpin/run.py --lair-copy work/deleg_lr/lair
python3 bench/l3/mcpin/run.py --lair-copy work/deleg_lr/lair --only cases --hand-only
python3 bench/l3/mcpin/run.py --lair-copy work/deleg_lr/lair --only mutants
python3 bench/l3/mcpin/run.py --only perf --rounds 3
```

`--lair-copy` takes a directory containing the pinned `src/` tree.
The minimal copy needs `src/backend/inputs/{mcp,common}.ts` and
`src/backend/requests/common.ts`. If supplied, `src/shared/contracts.ts`
also pins the engine and mode lists. Without the flag the driver reads
all four files with `git show` from `/Users/spica4345/Projects/lair`.

## Performance

Smoke only (PC Linux, median of 5 rounds), owed to REMEAS-n. Only two cells
exceed 1.0x: `import_keys_ok` M is 1.31x on rs/rust (range 1.25-1.95) and
2.29x on rs/llvm (2.04-2.67). The Pruv port re-scans the length of each
`Vec<String>` item on every call (LMAPIZ-P1 / LMAPGC-P1), recorded as
LMAPLR-P1. `import_keys_ok` L is 0.98x / 0.90x, `url_ok` L is 0.90x / 0.98x
and `mcp_oauth_port` tiny is 0.96x / 0.96x.
