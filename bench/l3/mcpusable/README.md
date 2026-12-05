# LMAP-CB: usable MCP servers for a chat, MCP switch lock (Lair @ 653ace14)

The whole of Lair's `src/logic/session-mcp-servers.ts`: which app MCP servers a chat can use (`usableMcpServers`,
`sessionMcpServersOf`), the record's engine (`engineIdOf`), and whether the model picker locks the MCP switch
(`sessionMcpLocked`), with `isRetiredEngine` and the `ENGINE_IDS` / `RETIRED_ENGINE_IDS` tables it reads. Hand Rust
first (`hand/mcpusable.rs`), Pruv in the same structure (`root.pruv`), contracts pin the values. Node runs the Lair
lines as the judge.

## Pieces (Lair commit 653ace14)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/contracts.ts` `ENGINE_IDS` | 472 | `engine_id(k) -> String`, `engine_count()` (LMAPAL-G2) |
| same file, `RETIRED_ENGINE_IDS` (empty today) | 475 | `retired_engine_count()`; the walk stays in `retired_index` |
| `src/logic/engines.ts` `isRetiredEngine` | 4-6 | `retired_index(is_string, value) -> i64` (`-1` = not retired; isRetiredEngine is `>= 0`) |
| `src/logic/session-mcp-servers.ts` `engineIdOf` | 6-13 | `engine_id_of(is_string, value) -> i64` |
| same file, `usableMcpServers` | 15-21 | `usable_mcp_servers(enabled, engine_on, scope_all, scope_project, engine, has_project, project) -> Vec<i64>` |
| same file, `sessionMcpServersOf` | 23-27 | `session_mcp_servers_of(.., has_session, temporary, is_string, value, has_project, project) -> Vec<i64>` |
| same file, `sessionMcpLocked` | 29-37 | `session_mcp_locked(has_last, status, has_mode, mode) -> bool` |

Lines 1-5 are comments and imports. The judge runs 37 lines in 4 pieces, each asserted once against the file at
653ace14. Callers for context: `src/renderer/session-mcp.ts`, `src/renderer/model-picker.ts`,
`src/remote/phone-chat-more.ts`.

Port notes:
- Engine codes: the `ENGINE_IDS` position (codex 0, claude 1, agy 2, grok 3, opencode 4, kiro 5, qwen 6, gemini 7,
  copilot 8, cursor 9); a retired id is `10 +` its `RETIRED_ENGINE_IDS` position. The list is empty today, so
  `retired_index` keeps the walk over a one-entry table holding the `RetiredEngineId` placeholder `'none'` and walks
  its first `RETIRED = 0` entries. Pruv has no empty static `str` table (`[str; 0] = []` and `ref [str]` are refused),
  hence the placeholder; the hand does the same so the structure matches. A new retired id is one table entry and one
  `RETIRED` bump in both.
- `engineIdOf(value: unknown)`: `(is_string, value)`, the value `''` when it is not a string; anything that is not a
  known id (non-string, `''`, case or space near misses) is codex 0.
- Servers come as per-field columns (LMAPAM-P1). `engine_on[i]` is `server.engines[engine]`, a string-keyed record
  read on the host (LG-16); in `sessionMcpServersOf` the host reads it at `engine_id_of(..)` (the harness calls the
  lane's own `engine_id_of` for that). Results are server indices in order; the host maps them back to the objects.
- `Boolean(projectId)` is `has_project && project != ''`; `scope.kind === 'all'` is `scope_all[i] != 0`.
- `session.temporary === true` is the `temporary` flag (the host passes false for absent, `false` or a non-boolean).
- `sessionMcpLocked`: `has_last` is "the last turn's status is defined" (session, turns, a last turn and its status all
  present); `mode` as `(has_mode, mode)`.
- No known differences (no KD rows): every comparison is exact string equality, so the port matches the TS byte for
  byte.

Contracts (z3): `engine_id_of` in `[0, 10)`, non-string and short values are codex, `agy` is 2; `usable_mcp_servers`
empty for agy, indices in range and strictly increasing, each picked server enabled and on with an all scope or a
real project, and all `n` picked when every server is enabled, on and all-scope (so an always-empty result does not
prove); `session_mcp_servers_of` empty for no session or a temporary one, plus the same facts; `session_mcp_locked`
false with neither a status nor a mode, true for `plan`, false for status / mode lengths no locking value has.

## Run

```
python3 bench/l3/mcpusable/run.py                  # structure + cases + mutants + perf
python3 bench/l3/mcpusable/run.py --only cases     # judged cases on rs/rust and rs/llvm
python3 bench/l3/mcpusable/run.py --only mutants
python3 bench/l3/mcpusable/run.py --only perf [--rounds 41] [--cells 20:100,10000:100000]
```

`cases` needs Node 26 and the Lair checkout (`git show 653ace14:...`), or `--lair-copy DIR` holding the three `src/`
files at 653ace14. On the PC Linux lane:
`work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/mcpusable/run.py --only cases --lair-copy <copy>'`.

## Results (2026-12-04)

- Structure: 8 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases (PC Linux lane, seed 1, 4000 random): 5095 cases (C 1, E 614, U 1523, S 1431, L 1526), 0 unexplained
  differences on rs/rust and rs/llvm, hand and Pruv. No KD rows.
- Mutants 14/14 killed: 10 rejected by the verifier (`of_fallback`, `of_nonstring`, `agy_code`, `usable_enabled`,
  `usable_scope_all`, `usable_boolean`, `session_temp`, `locked_has_last`, `locked_plan`, `locked_and`), 4 by cases
  (`id_name` 1, `of_table_skip` 33, `usable_project_eq` 473, `locked_stopping` 95).

## Perf (Mac only, PC remeasure owed)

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

## Perf (PC Linux, REMEAS-2, K=5)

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
