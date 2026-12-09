# phonelists (LMAP-XE)

Lair dc75b4738 `src/remote/phone-chat-more.ts`: the pure result mappings of three phone requests, each written as the
`JSON.stringify` text of the Lair value into one reserved `String`.

| entry | Lair | output |
|---|---|---|
| `command_allows_of(items, total, next_offset)` | `listCommandAllows` 55-65 | one page of the "keep allowing" command list |
| `multi_send_of(results)` | `multiSendTargets` 189-196 | per-target results of sending one text to several chats |
| `session_mcp_of(s)` | `listSessionMcp` 224-231 | the app MCP servers this chat can pick (off, login required, locked) |

Host side: every await and request body, `ChatMoreHost`, the `engines[engine]` string-keyed read (`Server.engine_on`),
`typeof` reads of the session engine, the last turn's status and mode, and the `String(n)` text of number args.

## Copied read-only
- bench/l3/phonesteer: `space_at`, `space_before`, the `scrub` byte scan with its helpers, `push_escaped`, `lit`,
  `text_val`, `uint_val`, `put`, `scrubbed_val`, `finite`, and the `ArgVal` / `WireArg` / `WireText` types.
- bench/l3/phonemore: `bool_val`.
- bench/l3/mcpusable: `retired_index`, `engine_id_of`, `usable_mcp_servers`, `session_mcp_servers_of`,
  `session_mcp_locked`.

## Changes to the copies
- Servers are `Vec<Server>` records instead of mcpusable's per-field columns (LMAPAM-P1 shape); the loop reads fields
  through `vec_get::<Server>`.
- The engine is an `Engine` enum and `retired_index` returns `Option<usize>` (the retired list is empty), not i64 codes.
- The i18n writer here has no `isWireText` filter, because `multiSendTargets` copies `key` / `args` as they are. A
  non-finite number arg writes `null`, as `JSON.stringify` does.

## Run
    python3 run.py                      # structure, cases (rs/rust and rs/llvm), mutants
    python3 run.py --only perf --rounds 9
The judge runs the whole async Lair functions with a fake host (source read with `git show`, or `--lair-copy DIR`).
