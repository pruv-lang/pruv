# mcpwire (LMAP-QE)

Pure wire judgements of the Lair MCP client, ported from `src/backend/mcp-client.ts` at Lair commit `5f14b25b`.
The host keeps the stream buffer, TextDecoder, JSON.parse, early stop, spawn/fetch/timers, createHash and the error
classes; this piece owns the byte/text decisions only.

## Pieces

| Entry | Lair lines (at 5f14b25b) |
|---|---|
| `challenge_param` (kind 0 `scope`, 1 `error`) | 41-45 |
| `rpc_error_code`, `rpc_error_app_text` | 88-91 |
| `one_line`, `last_line` | 116-124 |
| `server_reply_code`, `stdio_kind`, `stdio_line_ok` | 130-133, 163-180 |
| `sse_payloads`, `sse_rest_start`, `text_too_big` | 59 (MAX_LINE), 376-420 |
| `status_failure_code`, `is_insufficient_scope` | 347-364 |
| `pick_kind` | 371-374 |
| `tools_full`, `tools_more` | 61-62, 512-534 |
| `usable_tool_name`, `desc_keep`, `tool_flags` | 630-646 |

Not ported: `cancelParams` (constant text, LMAPIW-P1) and everything that needs JSON, I/O or timers.

Files: `hand/mcpwire.rs` (hand Rust), `root.pruv` (verified Pruv), `harness.rs` (both lanes behind one stdin protocol,
plus the smoke bench with a counting allocator), `judge.mjs` (oracle: runs the real pinned Lair lines in Node),
`run.py`.

Hand Rust walks bytes as `u8`/`usize` (LMAPHE-S1); the Pruv port has the same loops and allocation spots.
UTF-16 units are counted from UTF-8 (lead byte >= 240 counts 2).

## Known differences (spec-judged, not unexplained)

- KD-1 `cut`: a character straddling a cut is dropped whole; the judge strips a trailing lone high surrogate.
- KD `undefinedAsEmpty`: a missing `challengeParam` and `""` are the same result.
- Lair finding (not copied, reproduced by the judge): an SSE chunk that ends in CR ends its line, so CR | LF split over two
  chunks gives a spurious blank-line dispatch.

## Run

```
python3 bench/l3/mcpwire/run.py --lair-copy <dir with src/backend/mcp-client.ts at 5f14b25b> [--seed 1 --random 600]
python3 bench/l3/mcpwire/run.py --only mutants --lair-copy <dir>
python3 bench/l3/mcpwire/run.py --only perf --rounds 25     # smoke only
```

Without `--lair-copy` it reads the file from `$LAIR_REPO` (default `~/Projects/lair`) with `git show 5f14b25b:...`.
`PRUVC_RS` overrides the compiler (default `pruvc-rs/target/release/pruvc`). rs/llvm links through
`llvm_lto.bench_link_args`. On the PC lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/mcpwire/run.py ...'`.
