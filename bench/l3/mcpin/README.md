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

`key_rows_new` validates the keys once and stores them in the sealed `KeyRows` record (R-6f-20);
`import_keys_ok` borrows the record, like hand Rust's `KeyRows` newtype. The timed
`import_keys_ok` calls reuse a record built once outside the timed region.

PC Linux, 15 rounds alternating hand and Pruv, Pruv/hand median (min-max), 2026-12-06:

| cell | rs/rust | rs/llvm |
|---|---|---|
| `import_keys_ok` M | 1.038 (0.94-1.15) | 1.018 (0.96-1.13) |
| `import_keys_ok` L | 1.002 (0.97-1.06) | 0.989 (0.95-1.03) |
| `key_rows_new` L (clone + build + check) | 1.008 (0.98-1.05) | 1.774 (1.72-1.80) |
| `url_ok` L | 0.996 | 1.000 |
| `mcp_oauth_port` tiny | 0.985 | 0.995 |

Before the port `import_keys_ok` M was 1.31x (rs/rust) and 2.29x (rs/llvm). The hand and Pruv
distributions of the M cell now overlap on both back ends (noise). The remaining over-1.0x cell is the
one-time rs/llvm constructor crossing of `Vec<String>` (1.77x, paid once per record). Memory was not
measured by this harness; both lanes move the same `Vec<String>` into the record and allocate nothing in the entry.
