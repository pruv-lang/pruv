# Voice start gate

This L3 benchmark ports `newVoiceGate`, `resetVoiceGate`, and
`feedVoiceGate` from Lair commit `85998d42`, `src/renderer/voice-gate.ts`.
The gate reports speech once at least 10 of the last 17 frames were voiced.
`zeroCrossRate` and `medianLevel` (floating point) are not ported; the host
computes `voiced`. The Node judge asserts the exact source lines and executes
them with `stripTypeScriptTypes`.

| File | Purpose |
| --- | --- |
| `hand/voicegate.rs` | Hand Rust reference and timing lane |
| `root.pruv`, `pruv.json` | Pruv port, proof contracts, manifest |
| `judge.mjs` | Pinned TypeScript oracle |
| `harness.rs` | Case driver and alternating timing lanes |
| `run.py` | Case generation, builds, comparison, mutants |

## Running

From the repository root, with Node (`stripTypeScriptTypes`), Rust, Clang,
and a built `pruvc`:

```sh
python3 bench/l3/voicegate/run.py                 # cases and mutants
python3 bench/l3/voicegate/run.py --smoke --rounds 3
```

`--lair-copy DIR` supplies `DIR/src/renderer/voice-gate.ts` from the pinned
commit on a machine without the Lair checkout.

## Port details

The TypeScript object `{ spoken: Uint8Array(17), at, count }` becomes a plain
`Gate { at: usize, count: i64 }` plus a 17-byte ring owned by the host and
passed `inout`, because a struct with a buffer or fixed-array field cannot
cross a host entry. Feeding a frame allocates nothing. Hand Rust has the same
signatures and the same constant-time entry checks.

Contracts state the exact ring write, index wrap, count change and result of
one feed, and that the count stays equal to the number of set cells (and
within 0..17) when it was so on entry. The latter is conditional so the entry
does not scan the ring on every frame. `run` returns strictly increasing
indices, none below 9, and exactly `9..len` for an all-voiced signal.

## Known differences from the TypeScript

None in the compared behaviour (feed result, index, count, ring contents,
reset). The ring is a separate argument, so a host could pass a ring that does
not belong to the gate; the entry rejects a wrong length, index or count range
but does not recount the cells.

On rs/llvm the generated bindings return `sol::Gate` from `new_gate` but take
`sol::pruv_elements::Gate` in `reset` and `feed`, so a host copies the two
fields between them (the harness does).

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-9 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 40.3-43.5 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | feed M | 0.966 (0.933-1.035) | noise band (under median) |
| rs/rust | run L | 0.894 (0.881-0.903) | at or under hand |
| rs/llvm | feed M | 0.974 (0.831-1.019) | noise band (under median) |
| rs/llvm | run L | 0.875 (0.858-0.940) | at or under hand |

## Perf (PC Linux, REMEAS-9, K=5)

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 3.3-3.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | feed M | 1.038 (1.007-1.049) | over hand in every run |
| rs/rust | run L | 0.885 (0.858-0.896) | at or under hand |
| rs/llvm | feed M | 0.623 (0.623-0.687) | at or under hand |
| rs/llvm | run L | 0.853 (0.846-0.862) | at or under hand |

## Re-measure on the R-6p-21 ABI (GAPFIX-3B2, 2026-12-07, PC Linux, K=3 alternating processes x 3 rounds)

Not re-ported: a `[u8]` field in an entry record has no C ABI on rs/llvm (`codegen/unsupported_type`) and a `[u8]` field in a result
record is rejected on rs/rust (`type/entry_signature`), so `Gate` stays split from its `[u8]` ring (LMAPGM-G1 stays open).
`run.py --smoke --k 3` now runs one process per lane and reports time, allocs, peak heap and RSS. Ratio = Pruv / hand:

| cell | rs/rust | rs/llvm |
|---|---|---|
| feed M | 0.979 | 0.965 |
| run L | 0.919 | 0.972 |
| allocs, peak heap, RSS | equal (19 allocs and 4,194,321 B at L; RSS 1.001 / 1.000) | equal |
