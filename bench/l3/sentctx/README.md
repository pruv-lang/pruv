# sentctx (LMAP-EN, re-pinned and re-shaped by LMAP-AAV): the sent context skip rules

Port of the decision half of Lair `src/backend/sent-context.ts` at commit **dc75b4738** (byte-identical to the first
pin, 590e20c4): which context blocks a resumed engine request may leave out, and which prints a finished request records
on its thread binding. Hand Rust was written first (`hand/sentctx.rs`); `root.pruv` has the same types and fns in the
same order with the same matches and branches, plus contracts.

## Pieces

| Lair dc75b4738 `src/backend/sent-context.ts` | Port | Kind |
|---|---|---|
| :6-9 `SentContext`, `ContextBlock`, `ContextBlocks` | `Prints`, `Block`, `Prints` (the print of each block that has text) | intent |
| :11 `BLOCKS` (memory, rules, output) | `Block` variant order; the three blocks are written out one by one (LMAPPLAN136-G1) | intent |
| :17 `RESENDLESS_ENGINES` (`claude`, `codex`) | `Engine` (threadslot's ENGINE_IDS), `resendless(Option<Engine>)` | intent |
| :20 `contextFingerprint` (sha256 hex, 16 chars) | host param: one print per block that has text | host (crypto) |
| :22-30 `ContextPick` | `ContextPick { send: BlockSet, pending: Prints, skipped }`; `resumeThreadId` and the texts stay with the host | intent |
| :36-52 `pickContextBlocks` | `pick_blocks` (+ `reusable_thread`, `already_sent`, `same_print`, `has_text`, `pending_print`) | intent |
| :55-58 `withoutSentContext`, :75-83 `markCompacted` | `compact_drops(Option<Binding>)` (the drop test; the copy and the `compacted` flag stay on the host) | intent |
| :89-100 `recordCompleted` | `record_completed` -> `Option<Prints>` (None = the early return; all None drops the field) | intent |
| :63-73, :103-105 `SentContexts` map, `pick`, `forget` | host (the pending map by turn id) | host |

No bugs or accidents found: every case agrees with the Lair lines on both back ends, with no known differences.
Two edges are covered and match Lair exactly: an empty resume id never skips (`Boolean('')`), and a `rewind`
object `{}` counts as set (it is truthy). There are no known differences (no KD).

## Entries

- `resendless(engine: Option<Engine>) -> bool`. The host maps the exact engine string; any other string is None.
- `pick_blocks(engine: Option<Engine>, resume: Option<String>, binding: Option<Binding>, prints: Prints) -> ContextPick`.
  - `Binding { thread_id: Option<String>, fork, rewind, sent: Option<Prints> }`; `sent` None = no `sentContext` field.
  - Proved: pending holds a print exactly where `prints` does for claude / codex and nothing otherwise; send ⊆ present;
    without a skip every present block is sent; a skip leaves a present block out; no skip for an unlisted engine, a
    missing resume or a missing binding. An empty resume, `fork` and `rewind` are asserted inside `reusable_thread`.
- `record_completed(waiting: Option<Waiting>, bound_thread: Option<String>, thread: str) -> Option<Prints>`.
  - `Waiting { pick: ContextPick, resume: Option<String>, compacted }`; `bound_thread` is the slot binding's
    `threadId`.
  - Proved: no write without a pending entry or a bound thread; `kept_prints` holds a print exactly where pending does
    and the request resumed the thread or sent the block (so kept ⊆ pending, and without a resume kept = pending ∩ sent).
- `compact_drops(binding: Option<Binding>) -> bool`. Proved: false without a binding.

Thread id and print comparisons use `string_eq` (hand Rust `==`). They are not stated in contracts (LMAPBZ-C1), so
cases and mutants pin them.

## How to run

```
python3 bench/l3/sentctx/run.py                 # cases, mutants, structure, perf
python3 bench/l3/sentctx/run.py --only cases    # or mutants | structure | perf
python3 bench/l3/sentctx/run.py --lair-copy DIR # DIR/src/backend/sent-context.ts at dc75b4738, without the Lair repo
```

The Lair repo is `$LAIR_REPO` (default `~/Projects/lair`). A lane without it gets the folder for `--lair-copy` from
`python3 work/gapfix14c7/prep_lair_copy.py bench/l3/sentctx`.

How the cases work:

- `run.py` builds fixed cases (every U+0000-U+001F in the ids, stored prints and block texts; every engine id plus
  `''` and `Claude`; empty resume; bindings without `threadId` / `sentContext`; compact and record variants), a grid of
  boundary cases and `--random` (default 3000) random P and R cases, seed `--seed`.
- It takes the judged Lair lines (3 and 6-106) by number, checks each range against its sha256 (`RANGES`) and writes
  them to `work/lair/sent.ts`, with `EngineThread` and `Session` given as `any`.
- `judge.mjs` runs those lines under Node:
  - P cases call `pickContextBlocks`.
  - R cases run `SentContexts` through pick, an optional `markCompacted` and `recordCompleted`, then print the slot
    binding.
- `harness.rs` runs hand Rust and Pruv on the same lines. For R cases it plays the host (the pending entry, the
  binding field writes). The packed numbers of the output protocol exist only in the harness.
- Built with the release `pruvc-rs/target/release/pruvc` on rs/rust and rs/llvm.

## Results (2026-12-10, LMAP-AAV)

- Cases: 14,503 judged (976 fixed, 13,527 boundary + random) on rs/rust and rs/llvm, with 0 unexplained and 0 known
  differences for both hand and Pruv. P 3,884 (494 that skip), R 10,619.
- Mutants: 22 of 22 killed: 14 refuted by the verifier, 6 detected by the cases, 2 rejected as `verify_unknown`
  that the cases also detect in an unverified build.
- Structure vs hand: 7 types and 12 fns, 0 differences.
- Perf, smoke (PC Linux WSL, main d7728289 + LMAP-AAV, median of 15 interleaved rounds, 100,000 calls per cell).
  Ratio is Pruv / hand. Allocations (116,100 / 112,800 per cell), peak heap (48 B) and max RSS are the same in both
  lanes. The results are owned strings now, so both lanes allocate.

| cell | rs/rust | rs/llvm |
|---|---|---|
| pick_blocks | 0.861 | 1.422 (GAPS LMAPAAV-P1) |
| record_completed | 0.851 | 1.511 (GAPS LMAPAAV-P2: per-call record views and entry checks) |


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
median (min-max) of the per-run ratios. These counted numbers are for the earlier shape (codes and bit masks, pin 590e20c4).

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick n=100000 | 1.027 (1.011-1.158) | over hand in every run |
| rs/rust | kept n=100000 | 1.080 (0.520-1.118) | noise band (over median) |
| rs/llvm | pick n=100000 | 1.271 (1.265-1.309) | over hand in every run |
| rs/llvm | kept n=100000 | 1.535 (1.479-1.558) | over hand in every run |
