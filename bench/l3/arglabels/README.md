# Argument labels

This benchmark ports three Lair modules pinned at `fc7754176`.

| Source | Lines | Functions |
|---|---:|---|
| `src/backend/app-action-arg-labels.ts` | 60 | `label_prefix`, `arg_prefix`, `reused_count`, `own_count`, `arg_label_key` |
| `src/backend/app-tool-names.ts` | 16 | `app_mcp_server`, `app_tool_name` |
| `src/desktop/targets/storage-copy-keys.ts` | 23 | `host_suffix`, `device_copy_key_count`, `device_copy_key_at`, `copies_to_host`, `copy_max_keys`, `copy_max_chars` |

The judge checks full SHA-256 digests and line counts before importing the TypeScript. The arg-labels copy gets one appended export for its private tables. The oracle has 326 OWN names and 11 REUSED names, with 337 distinct keys. The fixture checks every key and has independent cases for the removed `watch`, `sampleId` and `templateId`, plus the exact OWN results for `eventKey` and `schedule`.

## Hand Rust and Pruv structure

- `label_prefix`, `arg_prefix`, `app_mcp_server` each build a String from a fixed literal.
- `reused_count`, `own_count`, `device_copy_key_count`, `copy_max_keys`, `copy_max_chars` return the same `usize` constants.
- `arg_label_key` takes borrowed text. Both implementations scan the fixed REUSED table and, on a miss, the fixed OWN table with `usize` counters. Each hit makes one capacity-sized String and appends the corresponding prefix and name. A miss after both loops returns None.
- `app_tool_name` takes `Option<EngineId>` and `Tool`. One match selects the borrowed prefix and a second match selects the borrowed tool name. One builder appends both. The Pruv postconditions cover the exact output length for each combination. The harness decodes all ten engines plus undefined and all three tools.
- `host_suffix` writes ASCII `@` and the borrowed host into one capacity-sized String.
- `device_copy_key_at` takes a `usize` index, reads the same two-entry table and copies the selected string. The Pruv precondition covers the hand indexing bound.
- `copies_to_host` borrows byte views of both strings. Both implementations test the suffix bounds and `@` byte, walk the remaining bytes with a `usize` index, then search the fixed two-entry device table. Neither allocates a suffix.

## Run

Use Python 3, Node with TypeScript type stripping, rustc, clang, and the release Pruv compiler. `--lair-copy` takes the three files at their original relative paths. Without it, the runner reads the pinned Lair commit from `LAIR_REPO` (default `~/Projects/lair`).

```sh
python3 bench/l3/arglabels/run.py --only cases --lair-copy /path/to/pinned-lair
python3 bench/l3/arglabels/run.py --only mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/arglabels/run.py --only perf --rounds 9
```

Label and copy cells use 10,000 lookups at M and 1,000,000 at L. Copy keys use 32 bytes at M and 4,096 at L. Each pair alternates the lane order and verifies the checksums. The runner reports median elapsed time, allocation count, peak allocated bytes during lookup and process max RSS, including input preparation.
