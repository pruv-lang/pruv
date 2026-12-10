# LMAP-CB: usable MCP servers for a chat, MCP switch lock (Lair @ dc75b4738)

Re-pinned from 653ace14 and re-shaped into enums / records / `Option` by LMAP-AAM (2026-12-10).

The whole of Lair's `src/logic/session-mcp-servers.ts`: which app MCP servers a chat can use (`usableMcpServers`,
`sessionMcpServersOf`), the record's engine (`engineIdOf`), and whether the model picker locks the MCP switch
(`sessionMcpLocked`), with `isRetiredEngine` and the `ENGINE_IDS` / `RETIRED_ENGINE_IDS` tables it reads. Hand Rust
first (`hand/mcpusable.rs`), Pruv in the same structure (`root.pruv`), contracts pin the values. Node runs the Lair
lines as the judge.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/contracts.ts` `ENGINE_IDS` | 466 | `enum Engine`, `engine_id(e) -> str` (LMAPAL-G2) |
| same file, `RETIRED_ENGINE_IDS` (empty today) | 469 | `retired_position(value) -> Option<usize>` over `[str; 0]` |
| `src/logic/engines.ts` `isRetiredEngine` | 4-6 | `retired_index(id: Option<String>) -> Option<usize>` (isRetiredEngine is `Some`) |
| `src/logic/session-mcp-servers.ts` `engineIdOf` | 6-13 | `engine_of`, `engine_id_of(value: Option<String>) -> RecordEngine` |
| same file, `usableMcpServers` | 15-21 | `engine_on`, `usable_mcp_servers(servers: Vec<McpServer>, engine, project: Option<String>) -> Vec<usize>` |
| same file, `sessionMcpServersOf` | 23-27 | `session_mcp_servers_of(servers, session: Option<Session>) -> Vec<usize>` |
| same file, `sessionMcpLocked` | 29-37 | `session_mcp_locked(status: Option<String>, mode: Option<String>) -> bool` |

Lines 1-5 are comments and imports. `run.py` cuts the 37 judged lines out of the Lair repo by line number (`RANGES`)
and checks each range by SHA-256; no Lair source line is stored in this folder. Callers for context:
`src/renderer/session-mcp.ts`, `src/renderer/model-picker.ts`, `src/remote/phone-chat-more.ts`.

Port notes:
- `Engine`, `engine_id`, `retired_position`, `retired_index` and `engine_of` are copied from threadslot.
  `RecordEngine` is `Live(Engine)` or `Retired(position)`; the retired list is empty today and the walk stays.
- `engineIdOf(value: unknown)`: a non-string is `None`; anything that is not a known id (`''`, case or space near
  misses) is codex.
- A server is `McpServer { enabled, engines: EngineFlags, scope: Scope }` with `Scope { All, Project(id) }`, as the
  Lair type. `server.engines[engine]` is `engine_on` over the ten flags (a retired id has no slot). Results are server
  indices in order; the host maps them back.
- `Boolean(projectId)` is `Some` and non-empty.
- `session.temporary === true` is the `temporary` flag (the host passes false for absent, `false` or a non-boolean).
- `sessionMcpLocked`: `status` is `Some` when the session, its turns, a last turn and its status all exist.
- Language-forced difference: hand `engine_of` is a `match` on the text, Pruv a `string_eq` chain (LMAPAAF-G1). The
  structure check compares types, signatures, loops, reservations and pushes (0 differences).
- No known behaviour differences (no KD rows): every comparison is exact string equality.

Contracts (z3): `engine_id_of` is codex for a non-string or a value shorter than 3, `agy` is Agy; `engine_on` returns
the flag of each live engine and false otherwise; `usable_mcp_servers` empty for agy, indices in range and strictly
increasing, each picked server enabled with its engine flag on and an all scope or a given project, and all `n` picked
when every server is enabled, on and all-scope (so an always-empty result does not prove); `session_mcp_servers_of`
empty for no session or a temporary one; `session_mcp_locked` false with neither a status nor a mode, true for `plan`,
false for status / mode lengths no locking value has.

## Run

```
python3 bench/l3/mcpusable/run.py                    # structure + cases + mutants + perf
python3 bench/l3/mcpusable/run.py --only structure
python3 bench/l3/mcpusable/run.py --only cases       # judged cases on rs/rust and rs/llvm
python3 bench/l3/mcpusable/run.py --only mutants
python3 bench/l3/mcpusable/run.py --only perf [--rounds 41] [--cells 20:100,10000:100000]
```

The runner needs Node 26 and the Lair repo (`~/Projects/lair`, or `LAIR_REPO`), or `--lair-copy DIR` holding the three
`src/` files at dc75b4738. On the PC Linux lane, first run `work/gapfix14c7/prep_lair_copy.py bench/l3/mcpusable`, then
`work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/mcpusable/run.py --only perf --lair-copy bench/l3/mcpusable/gapfix14c7_lair'`.

## Results (2026-12-11, LMAP-GF29C: main 6f27c1be + `scope: Scope`)

- Structure: 9 fns and 6 types, 0 differences.
- Cases (Mac): 5655, 0 unexplained differences on rs/rust and rs/llvm, hand and Pruv.
- Mutants (Mac) 18/18 killed: 6 by cases, 12 rejected by the verifier.

Perf smoke (PC Linux, one run of 21 rounds, Pruv / hand; allocations and peak heap equal in every cell):

| cell | rs/rust | rs/llvm | before (LMAP-AAM): rs/rust, rs/llvm |
|---|---|---|---|
| usable M | 1.079 | 1.188 | 1.123, 1.792 |
| engine_id_of M | 1.088 | 0.914 | 1.091, 0.840 |
| usable L | 1.680 | 1.892 | 1.376, 2.950 |
| engine_id_of L | 1.013 | 0.900 | 1.013, 0.788 |

The rs/llvm per-call copy of the server list is gone (L peak heap 529152 -> 49152 B). The `usable` L ratio is still
the largest: Pruv 22.8 us against hand 13.6 us on rs/rust (before: 22.2 against 16.2 us, so hand got faster with the
enum field and Pruv did not). Not profiled. GAPS rows LMAPAAM-P1..P6.

## Results (2026-12-10, LMAP-AAM)

- Structure: 9 fns and 5 types, 0 differences.
- Cases (Mac, seed 1, 4000 random): 5655 cases (C 1, E 716, U 1643, S 1570, L 1725; 560 of them fixed), 0 unexplained
  differences on rs/rust and rs/llvm, hand and Pruv.
- Mutants 18/18 killed: 6 by cases (`id_name`, `usable_boolean`, `usable_project_eq`, `locked_stopping`,
  `cursor_to_copilot`, `session_ignores_project`), 12 rejected by the verifier.

## Perf smoke (2026-12-10, PC Linux, one run of 21 rounds)

Ratio = Pruv / hand. M = 20 servers / 100 values, L = 10,000 servers / 100,000 values.

| cell | rs/rust time | rs/rust allocs, peak heap | rs/llvm time | rs/llvm allocs, peak heap |
|---|---|---|---|---|
| usable M | 1.123 | 1000/1000, 512/512 B | 1.792 | 1500/1000, 1056/512 B |
| engine_id_of M | 1.091 | 0/0, equal | 0.840 | 0/0, equal |
| usable L | 1.376 | 11/11, 49152/49152 B | 2.950 | 12/11, 529152/49152 B |
| engine_id_of L | 1.013 | 0/0, equal | 0.788 | 0/0, equal |

Max RSS (Pruv / hand, kB): M cells 1760/1760 on both; L cells rs/rust 7852/7848, rs/llvm 8320/7852.

The rs/llvm `usable` cells are over 1.5x because the entry wrapper rebuilds the server list on every call
(`view_McpServer` per element into a new Vec, 48 B per server): `McpServer` holds a nested record and an
`Option<String>`, which GAPFIX20-E1 still copies. GAPS rows LMAPAAM-P1..P6. The sections below are history of the
earlier column-shaped port.

## History: results (2026-12-04, column shape, 653ace14)

- Structure: 8 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases (PC Linux lane, seed 1, 4000 random): 5095 cases (C 1, E 614, U 1523, S 1431, L 1526), 0 unexplained
  differences on rs/rust and rs/llvm, hand and Pruv. No KD rows.
- Mutants 14/14 killed: 10 rejected by the verifier (`of_fallback`, `of_nonstring`, `agy_code`, `usable_enabled`,
  `usable_scope_all`, `usable_boolean`, `session_temp`, `locked_has_last`, `locked_plan`, `locked_and`), 4 by cases
  (`id_name` 1, `of_table_skip` 33, `usable_project_eq` 473, `locked_stopping` 95).

## History: perf (Mac only)

Hand and Pruv run alternately round by round (even rounds hand first, odd rounds Pruv first); median ns per call,
ratio = Pruv / hand. Two runs (21 and 41 rounds) on a loaded Mac (load 7-8). M = 20 servers / 100 values,
L = 10,000 servers / 100,000 values. Allocations equal on every cell (usable: one result Vec per call, 1000/1000 at M,
11/11 at L; engine_id_of: 0).

| cell | rs/rust run 1 | rs/rust run 2 | rs/llvm run 1 | rs/llvm run 2 |
|---|---|---|---|---|
| usable M (20) | 0.972 | 1.053 | 1.096 | 1.090 |
| usable L (10,000) | 0.890 | 0.865 | 1.075 | 1.033 |
| engine_id_of M (100) | 1.023 | 1.042 | 0.872 | 1.050 |
| engine_id_of L (100,000) | 0.706 | 0.999 | 0.920 | 0.921 |

The rs/rust cells stay on the gate (usable M straddles 1.0 across runs: 0.972 / 1.053, noise on a loaded Mac). The
rs/llvm usable M cell is over 1.05 in both runs and usable L in one: recorded here, cites LG-LLVM-9, off the gate.
Hot loops compare entries directly (the local table in `engine_id_of`, `string_eq` on the column in
`usable_mcp_servers`); no text-constant fn is called per element (STR-COPY-1).

## History: perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | usable n=20 | 1.046 (1.025-1.050) | over hand in every run |
| rs/rust | engine_id_of n=100 | 0.915 (0.902-0.942) | at or under hand |
| rs/rust | usable n=10000 | 1.027 (1.012-1.035) | over hand in every run |
| rs/rust | engine_id_of n=100000 | 0.912 (0.876-0.954) | at or under hand |
| rs/llvm | usable n=20 | 0.975 (0.949-0.995) | at or under hand |
| rs/llvm | engine_id_of n=100 | 0.598 (0.586-0.604) | at or under hand |
| rs/llvm | usable n=10000 | 0.975 (0.955-0.993) | at or under hand |
| rs/llvm | engine_id_of n=100000 | 0.605 (0.591-0.623) | at or under hand |
