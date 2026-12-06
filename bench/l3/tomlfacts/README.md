# Toml facts

Pure parts of Lair `src/backend/migrate/work-checkup-extras.ts` at `330f069f` (the file is identical at `330f069f` and the Lair `HEAD` used for this port): the Codex `config.toml` line scanner and hook counter, and the pack helpers. Lair line numbers below are the corrected ones in that file.

| File | Role |
| --- | --- |
| `root.pruv`, `hand/tomlfacts.rs` | The Pruv port and the hand Rust reference with the same structure |
| `harness.rs` | Case output (`cases <file>`) and alternating-order perf (`perf <rounds>`) with checksum comparison |
| `judge.mjs`, `lair-lines.ts` | The excerpt of Lair lines 20-21, 35-43, 45-84, 86-107, 109-167, 193-199, 283-287, 304-307, 311-317 is asserted equal to the pinned file, then the real functions run in a VM |
| `cases.py`, `run.py`, `pruv.json` | Case generator and mutants, build of both backends, mutant check, project config |

## Run

```sh
python3 bench/l3/tomlfacts/run.py --lair-copy /path/to/pinned-copy --hand-only
python3 bench/l3/tomlfacts/run.py --lair-copy /path/to/pinned-copy --backend both
```

The copy needs `src/backend/migrate/work-checkup-extras.ts` at its original path (`git show 330f069f:src/backend/migrate/work-checkup-extras.ts`). The default location is `_lair` in this folder; it is not committed. There is no Lair checkout on the PC, so keep the copy in the work tree and send it with `linuxrun.sh`. `--only cases|mutants|perf`, `--seed`, `--random`, `--rounds`, `--pruvc` work as in workundo.

A case line is the entry name and its arguments: integers in decimal, text as `x` plus UTF-8 hex, lists as comma-joined values (`-` for empty). The judge prints one line per case.

## Pieces

| Entry | Lair lines | Notes |
| --- | --- | --- |
| `toml_facts(text)` | `codexExtFacts` 110-167 | facts code = flags + 8 * hook count; flags 1 skills config, 2 agents off, 4 hooks off |
| `toml_hooks_count`, `toml_hooks_events` | 110-167 | count; event names sorted by UTF-8 bytes (KD-3), deduplicated |
| `scan_line` | `tomlScan` 51-88 | one line into a reused `bare` String; multi-line state 0 / 1 `'''` / 2 `"""` |
| `close_group`, `feed_inline` | 90-94, 96-108 | handler tables plus inline elements; bracket and brace depth |
| `pack_names_*`, `pack_hooks_*` | `packNames` 283-288, `packHooks` 304-309 | count capped at 200, `more` flag, first eight names in byte order |
| `pack_verdict` | `verdictOf` 311-317 | 0 used, 1 only, 2 off, 3 unknown, 4 unread |

## Known differences (KD)

- KD-1: Lair `\s` is Unicode; the port uses the ASCII set (the judge's spec variant uses `[ \t-\r]`).
- KD-3: Lair sorts names by UTF-16 code units; the port sorts by UTF-8 bytes (spec variant: `Buffer.compare`). Events are ASCII letters only.
- `scan_line` takes `bare` by value and returns a struct (`inout String` is LG-15); the hand keeps `&mut String`.

Hand Rust walks `u8` with `usize` indexes and never widens to `i64` (LMAPHE-S1). Entries over `Vec<String>` follow LMAPIZ-P1. Smoke cells: `toml_hooks_count` L, `toml_hooks_events` M, `pack_verdict` tiny; 11 mutants (judge kills all).
