# Record dialog text

This piece ports Lair's `src/desktop/records-text.ts` at commit `8bd72631`.
The judge executes the pinned TypeScript against the real i18n core and
`desktopSystem.records.*` dictionary in Korean and English.

| Piece | Entries |
| --- | --- |
| Display names | `names_list`, `unreadable_files` |
| Backup | `backup_type`, `backup_title`, `integrity_text`, `match_text`, `backup_found`, `backup_message` |
| Restore | `restore_question` |
| No new chats | `import_nothing_detail` |
| Import preview and result | `filed_part`, `rest_count`, `import_question`, `import_result_detail` |
| Attachment state | `attach_code`, `attach_found`, `attach_lost`, `attach_text` |

## Running

Use Python 3, Rust, and Node with TypeScript stripping and synchronous module
hooks (Node 22.18 or later). Compiler lanes use an existing Rust-built
`pruvc` binary and LLVM linking uses Clang.

```sh
python3 bench/l3/recorddialogtext/run.py --only judge
python3 bench/l3/recorddialogtext/run.py --only hand
PRUVC_RS=/path/to/pruvc python3 bench/l3/recorddialogtext/run.py --only cases --random 200 --seed 42
PRUVC_RS=/path/to/pruvc python3 bench/l3/recorddialogtext/run.py --only mutants
PRUVC_RS=/path/to/pruvc python3 bench/l3/recorddialogtext/run.py --only perf --smoke
```

The default runs the oracle comparisons and mutants on rs/rust and rs/llvm.
`--no-verify` skips proofs, so mutants must be detected by the oracle alone.
`--only judge` checks the source pins and generates expected results.
`--only hand` also compares the complete dialogs against the Rust implementation.
The performance smoke run reports lane medians, Pruv/hand time ratios, and
allocation or reallocation counts per call. The question cells build the host
lines once and time only the port calls. Timing reads result bytes without a
UTF-8 check, so the owned rs/llvm result is not charged for the harness.

The driver reads Lair from `$LAIR_REPO` or `~/Projects/lair`. On a machine
without Lair, pass `--lair-copy DIR` with the pinned files in their original
paths:

- `src/desktop/records-text.ts`
- `src/shared/i18n/core.ts`
- `src/shared/i18n/desktop-system.ts`
- `src/shared/lair-import-types.ts` and `src/shared/records-bridge.ts` for type reference

Generated files go under the ignored `work/` directory.

## Host responsibilities and differences

The host fills translated fragments, chooses the locale, formats dates, file sizes
and numbers, and resolves wire translations. It passes head and tail fragments for
templates whose list the port builds. The names-list head/tail include the translated
omitted count. Rust fixture instructions insert actual outputs into later translated
fragments before calling the dialog builders. The judge's wire stub returns a
marked localized value when present and otherwise returns the original fallback.

Backup type is encoded as 0 (info) or 1 (warning). The archive flag uses 0
(unknown), 1 (absent), or 2 (present). Attachment status uses 0 (no folder),
1 (all), or 2 (some). Counts used in subtraction are in the inclusive range
0 through 2^53. The failed-file and failed-reason vectors must have equal
lengths. Strings and limits use UTF-8 bytes. A builder returns an empty string if
its measured result would exceed the Pruv limit of 2^40 bytes. List builders
measure the selected entries and reserve once before emitting them.

The LLVM host ABI requires owned text results. `backup_title`, `integrity_text`,
`match_text`, and `attach_text` copy the selected borrowed text once into a
`String` in both implementations. The shared Pruv selection helper uses
`ref str from(a, b)` and statement branches for LMAPIQ-G1.
