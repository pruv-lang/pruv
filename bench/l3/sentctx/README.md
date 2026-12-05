# sentctx (LMAP-EN): the sent context skip rules

Port of the decision half of Lair `src/backend/sent-context.ts` at commit **590e20c4**: which context blocks a
resumed engine request may leave out, and which prints a finished request records on its thread binding. Hand Rust
was written first (`hand/sentctx.rs`); `root.pruv` has the same fns in the same order with the same loops and
branches, plus contracts.

## Pieces

| Lair 590e20c4 `src/backend/sent-context.ts` | Port | Kind |
|---|---|---|
| :11 `BLOCKS` (memory, rules, output) | `block_count`, slots 0/1/2, bit `1 << b` | intent |
| :17 `RESENDLESS_ENGINES` (`claude`, `codex`) | `engine_claude`, `engine_codex`, `resendless(engine)` | intent |
| :20 `contextFingerprint` (sha256 hex, 16 chars) | host param: one print per present block | host (crypto) |
| :36-52 `pickContextBlocks` | `pick_blocks` -> send mask \| pending mask << 3 \| skipped << 6 | intent |
| :55-58 `withoutSentContext`, :75-83 `markCompacted` | `compact_drops(has_sent_context)` (the drop test; the copy and the `compacted` flag stay on the host) | intent |
| :89-100 `recordCompleted` | `record_applies` (the early return) + `record_kept` (kept prints mask; 0 drops the field) | intent |
| :63-73, :103-105 `SentContexts` map, `pick`, `forget` | host (the pending map by turn id) | host |

No bugs or accidents found: every case agrees with the Lair lines on both back ends, with no known differences.
Two edges are covered and match Lair exactly: an empty resume id never skips (`Boolean('')`), and a `rewind`
object `{}` counts as set (it is truthy).

## Entries

- `pick_blocks(engine, resume, has_resume, has_binding, bound_thread, has_bound, fork, rewind, stored: Vec<String>,
  stored_has, prints: Vec<String>, present) -> i64`.
  - `stored` and `prints` hold 3 slots each; an absent slot holds `""`.
  - `stored_has` is the mask of keys in `binding.sentContext`; `present` is the mask of blocks with text.
  - Proved: the result range; the pending field equals `present` for listed engines and is 0 otherwise; no skip means
    every present block is sent; and no skip happens for an unlisted engine, a missing or empty resume, a missing
    binding or bound thread, `fork`, `rewind`, or `stored_has == 0`.
  - Proved on the locals before the return, not on the packed result: send ⊆ present, and a skip means send ≠ present.
- `record_applies(has_pending, compacted, has_binding, bound_thread, has_bound, thread) -> bool`.
- `record_kept(pending, sent, resume, has_resume, thread) -> i64`. Proved: kept ⊆ pending, pending ∩ sent ⊆ kept, and
  without a resume id kept = pending ∩ sent.
- `compact_drops(has_sent_context) -> bool`.

The thread ids and print comparisons use `string_eq` (hand Rust `==`). These comparisons are not stated in
contracts (LMAPBZ-C1), so cases and mutants pin them.

## How to run

```
python3 bench/l3/sentctx/run.py                 # cases, mutants, structure, perf
python3 bench/l3/sentctx/run.py --only cases    # or mutants | structure | perf
python3 bench/l3/sentctx/run.py --lair-copy DIR # DIR/src/backend/sent-context.ts at 590e20c4, without the Lair repo
```

How the cases work:

- `run.py` builds the cases: a grid of boundary cases plus `--random` (default 3000) random P and R cases, seed
  `--seed`. Engines, resume ids (absent, empty, up to 64 bytes, non-ASCII), bindings and block texts all vary.
- It copies the exact Lair lines into `work/lair/sent.ts`: line 3 (the `createHash` import) and lines 6-106. Each
  line is asserted to occur once, and `EngineThread` and `Session` are given as `any`.
- `judge.mjs` runs those lines under Node:
  - P cases call `pickContextBlocks`.
  - R cases run `SentContexts` through pick, an optional `markCompacted` and `recordCompleted`, then print the slot
    binding.
- `harness.rs` runs hand Rust and Pruv on the same lines. For R cases it plays the host (the pending entry, the
  binding field writes).
- Built with the release `pruvc-rs/target/release/pruvc` on rs/rust and rs/llvm.

## Results (2026-12-05, Mac)

- Cases: 13,527 judged on rs/rust and rs/llvm, with 0 unexplained and 0 known differences for both hand and Pruv. The
  mix is P 3,396 (318 that skip) and R 10,131 (S 2,894, N 6,418, _ 819).
- Mutants: 19 of 19 killed.
  - 12 are refuted by the verifier (`ensures`, `invariant_preserved` or `assert`).
  - 3 are detected by the cases: `bound_ignored` 185, `print_ignored` 172 and `kept_same_off` 176 cases. These are
    the `string_eq` pins.
  - 4 are rejected as `verify_unknown`, and the cases detect them too in an unverified build: `fork_ignored` 40,
    `resume_empty_ok` 74, `rewind_ignored` 68 and `pack_swap` 2,751 cases.
- Structure vs hand: fn list identical and 0 differences in loops, ifs, equalities and or-assigns per fn.
- Perf, smoke, loaded: median of 9 interleaved rounds, 100,000 calls per cell, with 16-char prints and thread ids of
  36-64 bytes. Ratio is Pruv / hand. No cell allocates in either lane.

| cell | rs/rust | rs/llvm |
|---|---|---|
| pick_blocks L | 1.11 | 1.74 |
| record_kept L | 1.04 | 1.34 |

  rs/rust cells and rs/llvm record_kept: smoke only, counted in REMEAS-n. rs/llvm pick_blocks at 1.74: cause and
  GAPS row in the LMAP-EN notes (per-call rs/llvm entry glue for the two `Vec<String>` params and the non-inlined
  foreign call; LMAPAU-P1 / LMAPAP-P1 family).

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick n=100000 | 1.027 (1.011-1.158) | over hand in every run |
| rs/rust | kept n=100000 | 1.080 (0.520-1.118) | noise band (over median) |
| rs/llvm | pick n=100000 | 1.271 (1.265-1.309) | over hand in every run |
| rs/llvm | kept n=100000 | 1.535 (1.479-1.558) | over hand in every run |
