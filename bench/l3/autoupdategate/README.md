# Engine auto-update gate

Port of the pure decisions in `src/backend/engine-auto-update.ts` at Lair `417befa1`. Hand Rust is `hand/autoupdategate.rs`. Pruv is `root.pruv`. Lair retains scheduling and I/O.

## Entries

| Entry | Meaning |
|---|---|
| `interval_ms`, `startup_delay_ms`, `soon_ms`, `max_failures`, `retry_ms` | Six-hour interval, five-minute startup delay, one-second soon delay, two failures, and five-second retry delay. |
| `eligible` | Whether settings and engine state allow an app-managed update to a newer version. |
| `stopped_by_failures` | Whether the same version has already reached the failure threshold. |
| `next_failure` | Increment the failure count for the same target, or start the count at one. |
| `block_of` | 0 clear, 1 in use by children, 2 another update takes priority. |
| `hold_code` | 0 keeps the existing item. Otherwise 1 writes a waiting item, with 2 added if a note is carried and 4 added if a busy count is written. |
| `settle_class` | 1 updated, 2 already latest, 3 cancelled, 4 held, 5 failed with note, 6 failed with no result. |
| `replay_failures` | Count skipped rows for one engine. Each row is `<version> <outcome>\n` with outcome `f` (failed), `u` (updated), or `h` (held). |

## What is proved and what is judged

Pruv contracts fix the constant values and eligibility predicate. They constrain the failure threshold and counter transitions, block precedence, hold flags, settlement classifications, and replay result bounds. The Node judge compares both lanes to decisions extracted from the pinned Lair source. In particular, the exact `replay_failures` skip count is judged by Node. Its Pruv contract only bounds the result between zero and the input length (contract gap LMAPKF-C1).

Known differences include host state represented by integers and flags. Lair owns the maps and timers and provides the result of the lane scan. Versions are compared byte for byte. String positions use `i64` in Pruv and `usize` in hand Rust (rows LMAPKO-G1 / LMAPLA-G1). See LMAPIW-P1 for the constant entries and LMAPJE-P1 for small calls.

## Running

From this directory, use the included Lair copy or pass a directory containing the pinned source at `src/backend/engine-auto-update.ts`.

```sh
python3 run.py --lair-copy .lair-copy --random 42 --reps 10
python3 run.py --only structure
python3 run.py --only hand --lair-copy .lair-copy
python3 run.py --only cases --lair-copy .lair-copy
python3 run.py --only mutants --lair-copy .lair-copy
python3 run.py --only perf --reps 10
```

Node must support `stripTypeScriptTypes`. The hand check needs Rust. The Pruv checks use the benchmark supervisor at `../supervisor/common.py` and its Rust and LLVM backends. `--backend rust` or `--backend llvm` selects a single backend for case and performance checks.

There are about 4200 cases with `--random 42` and 7076 with the default of 1000 random rounds. Nine mutants cover the stop threshold, repeated failure count, block precedence, lane conflict, carried note, updated/latest codes, cancellation, the Windows permission key, and the replay skip count.

The performance smoke cells are `replay_failures_M` (200,000 rows), `block_of_tiny`, and `stopped_by_failures_S` (equal version strings). The runner reports median time and allocation counts and the maximum paired Pruv-to-hand time ratio per cell and backend. Set `AUTOUPDATEGATE_PC_LINUX=1` on Linux for the “smoke, PC Linux” label.
