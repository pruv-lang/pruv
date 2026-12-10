# mcpin

This benchmark ports all 20 readers in `MCP_INPUTS` and `mcpImportKeysSchema`
from Lair commit `dc75b4738`, `src/backend/inputs/mcp.ts`. `hand/mcpin.rs` and
`root.pruv` use the same types, functions, parameters and branches in the same
order (`run.py --only structure` checks this). The identifier and UTF-16
helpers follow [viewinput](../viewinput/).

## Shape

- Picklists are enums picked from the raw string inside the module:
  `policy_of` (`McpPolicy`), `engine_of` (`Engine`), `mode_of` (`RequestMode`),
  `language_of` (`UiLanguage`), `source_of` (`IssueSource`), `jira_kind_of`
  (`JiraKind`).
- Fields the host only knows by type are `TextField`, `PolicyField`,
  `LimitField` and `BoolField`. Required booleans are `Option<bool>` and the
  Jira site is `Option<String>`.
- Each reader returns `bool`, or `Option` of what it keeps: `CallsRead`,
  `PortRead`, `LoginRead`, `Mentionable`, `IssueSave`, `ScanRead`, or
  `PolicyKeep` (with `KeptPolicy`). `None` is an absent result.
- Required id strings are `str` parameters. A non-string reaches them as `""`,
  which `id_ok` and `mcp_id_ok` reject the same way as a wrong type.
- `import_keys_ok(keys, original_len)` takes the present string keys and the
  original array length. The host distinguishes arrays and rejects present
  non-strings; the judge checks the sparse-array behaviour (all holes, present
  undefined, trailing holes).
- Lengths and positions are `usize` in hand Rust. Pruv indexes `str` with
  `i64`, so its limit functions return `i64`.

The numbered packet and the `[code, keep]` answer exist only in `harness.rs` and
`judge.mjs`. Lone surrogates become U+FFFD on the way to Rust, which keeps both
UTF-16 length and identifier acceptance. Returned objects use the original
JavaScript values. No known differences.

## Oracle

`judge.mjs` cuts these ranges from the Lair sources, erases the types and runs
them with a small Valibot stand-in; it compares whole returned objects with
`isDeepStrictEqual`. `run.py` checks the sha256 of each range first (`RANGES`):

| file under `src/` | lines |
|---|---|
| `backend/inputs/mcp.ts` | 1-136 |
| `backend/inputs/common.ts` | 94, 100, 105, 113 |
| `backend/requests/common.ts` | 71 |
| `shared/contracts.ts` | 135, 466 |

## Run

From the repository root with Node, Rust, Clang for LLVM and a built `pruvc`
(set `PRUVC_RS` when needed).

```sh
python3 bench/l3/mcpin/run.py                        # structure, cases, perf, mutants
python3 bench/l3/mcpin/run.py --only structure
python3 bench/l3/mcpin/run.py --only cases           # add --hand-only for rustc + Node only
python3 bench/l3/mcpin/run.py --only mutants
python3 bench/l3/mcpin/run.py --only perf --rounds 11
```

The sources are read with `git show` at `dc75b4738` from `LAIR_REPO` (default
`~/Projects/lair`). On a machine without a usable Lair repository, extract them
first with `python3 work/gapfix14c7/prep_lair_copy.py bench/l3/mcpin` and pass
`--lair-copy bench/l3/mcpin/gapfix14c7_lair`.

## Results

2026-12-11, main `8d7f3073` plus this re-port.

- Cases: 1887 (701 fixed), 0 differences for hand and Pruv on rs/rust and rs/llvm (Mac).
- Structure: 18 types, 48 fns, 0 differences.
- Mutants: 12/12 rejected by the verifier or killed by the cases.

Performance smoke, PC Linux, 11 alternating rounds, median Pruv/hand (min-max).
rs/rust allocated nothing in either lane and max RSS was equal.

| cell | rs/rust time | rs/llvm time | rs/llvm allocs (Pruv/hand) | rs/llvm peak heap B | rs/llvm max RSS KB |
|---|---|---|---|---|---|
| `import_keys_ok M` | 1.823 (1.659-2.227) | 2.342 (1.772-2.407) | 1/0 | 3/0 | 11704/11704 |
| `import_keys_ok L` | 1.005 (0.992-1.026) | 1.003 (0.996-1.016) | 1/0 | 3/0 | 11704/11704 |
| `url_ok L` | 0.991 (0.982-1.001) | 1.004 (0.919-1.012) | 0/0 | 0/0 | 11704/11704 |
| `mcp_oauth_port tiny` | 1.000 (0.994-1.011) | 1.410 (1.352-1.475) | 0/0 | 0/0 | 11704/11704 |
| `set_policy M` | 1.006 (1.000-1.029) | 1.293 (0.793-1.622) | 0/0 | 0/0 | 11704/11704 |
| `mentionable tiny` | 1.160 (1.141-1.173) | 1.502 (1.458-1.521) | 0/0 | 0/0 | 11704/11704 |

Over 1.0x (GAPS LMAPABF-P1..P11): `import_keys_ok` M is slower on both back ends
because the generated entry checks every key's length before the body, which
here does one compare per key. `mentionable` tiny on rs/llvm pays for building
views of two enum params around a body of a few nanoseconds. The `key_rows_new` L
cell of the earlier port is gone with the sealed `KeyRows` record.
