# mcphttp (LMAP-OD)

Pure judgement parts of Lair `src/backend/app-mcp-http.ts` (408 lines, Lair commit 54e1878a). Sockets, timers (the 408 body
timeout), `JSON.parse`, `decodeURIComponent`, `Number(content-length)`, `timingSafeEqual`, the `calls` / `listings` tables and the
`lastRelayList` cache bodies stay on the host. The entries take flags and caps from the host and return i64 codes (LMAPIW-P1).

## Pieces
- Admission: `route_scan` / `route_pick` (`/mcp`, `/mcp/<slug>`), `host_ok` (byte compare of `127.0.0.1:<port>`, `localhost:` for the hook door),
  `content_type_is_json` (cut at `;`, JS trim incl. NBSP, ASCII lower-case), `admit_verdict` (503 404 405 403 401 415 413 503 ladder),
  `read_verdict`, `after_read`.
- Envelope and dispatch: `envelope_verdict`, `method_code`, `cancel_pick`, `dispatch_pick`, `initialize_shape`, `list_branch`, `write_gate`, `can_write`.
- tools/call: `call_precheck`, `call_key`, `relay_name`.
- attach: `names_equal` (set equality over joined names with cumulative ends; duplicates collapse like `new Set`; borrowed-key map, LMAPKJ-P1).
- Webhook door: `hook_path_pick`, `event_header_ok` (UTF-16 length from UTF-8 bytes), `hook_admit_verdict`, `hook_result_status`, `hook_type_kept`.

The constant-time compare is the host's: Pruv only judges the length flag and the equal flag, so the timing property of `timingSafeEqual`
is a host property, not a Pruv one. Hand Rust walks bytes as `u8` / `usize` (LMAPHE-S1) and has structure diff 0 against `root.pruv`.

## Run
`python3 bench/l3/mcphttp/run.py --lair-copy bench/l3/mcphttp/lair-copy [--perf --rounds 3]` (Node judge, hand Rust, Pruv rs/rust and rs/llvm,
18 mutants). `judge.mjs` runs the pinned TS (type-stripped, SHA-256 asserted for the whole file and each excerpt) for the end-to-end rows
(D main door, W webhook door, N real `attach`) over raw sockets, and hash-asserted excerpts for the unit rows. `harness.rs` is the host
simulation: it calls the entries in ladder order from the judge's host facts. Wire format: `WIRE.md`. `lair-copy/` holds the pinned TS file.
Smoke cells are labelled smoke only (no perf gate), owed to REMEAS-n.
