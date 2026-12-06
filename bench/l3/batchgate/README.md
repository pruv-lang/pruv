# LMAP-NW — delegation delivery batches (Lair `delivery-batch.ts`)

Lair commit `ec8f9b03`. The decision ladders only; the host keeps the Session / Turn / Delegation objects, timers,
microtasks, callbacks, `composeDelivery`, `childResultOf`, `queueDelivery` and every record write.

| Piece | Lair file:line (`src/backend/delegation/delivery-batch.ts`) | Here | Judged on Lair lines |
|---|---|---|---|
| `steerDeliveries` gate before `composeDelivery` | 40-56 | `steer_pre` (0 go on, 1..9 the stop reason) | no (next bundle) |
| `steerDeliveries` after `composeDelivery` | 60-62 | `steer_post` (0 send, 10 none included, 11 Codex over 2 MiB) | no (next bundle) |
| `steerDeliveries` item filter | 47-52 | `qualifying_items` (host flags per queue item and per id) | no (next bundle) |
| `steerDeliveries` queue rewrite | 66-72 | `queue_rewrite` | yes (case Q, wrapped as `steerQueue`) |
| `acceptSteeredDelivery` queue rewrite | 126-132 | `accept_rewrite` | yes (case R, wrapped as `acceptQueue`) |
| `holdUnconfirmedSteers` | 143-150 | `hold_steers` | yes (case H, the whole function) |
| `releaseSteers` | 172-184 | `release_pick`, `steers_keep` | no (next bundle) |
| `waitingOf` | 215-217 | `waiting_of` | yes (case S) |
| `queueReady` | 273-286 | `ready_verdict` | yes (case S) |
| `queue` | 293-307 | `queue_ended`, `queue_hold`, `announce_fresh` | yes (case S) |
| `runEnded` | 238-246 | `run_end_path` | yes (case S) |
| `arm` | 333-341 | `timer_delay` | yes (case S) |
| `expire` | 344-354 | `expire_verdict` | yes (case S) |
| `afterQueued` | 327-331 | `drain_after` | yes (case S) |

Case S drives the exact `DeliveryBatches` class lines 214-355 (`settle`, `runEnded`, `expire`) with stub deps; `harness.rs`
runs the same host glue on both lanes and compares `calls|queue|waits|timers`.

Files: `hand/batchgate.rs` (hand Rust, written first), `root.pruv` (the port, same 17 `pub fn`s in the same order),
`harness.rs` (host glue + cases + perf), `judge.mjs`, `run.py`, `pruv.json`, `lair-copy/` (the Lair file at `ec8f9b03`
for lanes without the Lair repo).

No byte buffers here: the hand Rust indexes every array by `usize` (never widened to `i64`); flags and codes are `i64` as the entries' signatures say.

## Entries

- Delivery ids are flat flag arrays with cumulative `ends` (item `i` owns ids `ends[i-1]..ends[i]`); the host compares ids.
  `queue_rewrite` / `accept_rewrite` return per item `action (0 untouched, 1 rewritten, 2 dropped)` then one flag per id.
- status codes: running 0, completed 1, failed 2, timeout 3 (turns: interrupted 3, unknown 4); turn state for the
  batch checks: -1 no such turn, 0 running, 1 not running.
- `ready_verdict`: 0 no marked delegation, 1 wait, 2 arm the timer, 3 queue with `'rule'`.
- `queue_hold` returns `held + 2 * source + 8 * origin`; source 1 budget hold, 2 ended hold.
- `timer_delay`: marked time 0 means now; the min starts at an upper sentinel so no input overflows.

## Run

`python3 run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]`. The Lair lines are
hash-asserted piece by piece; the only edit is the constructor parameter property (not erasable by Node), spelled out.
Lanes: rs/rust and rs/llvm. Perf is smoke only (counted perf is REMEAS-n's job).

## Known differences and gaps

- LMAPKF-C1: no per-element `forall` on the ids of an entry (`ends` are clamped at run time); the fold completeness is
  judged by Node, not proved.
- LMAPJE-P1 / LMAPKR-P1 / LMAPJP-P1 (GAPS rows named in the brief): the flag-array entries keep `ensures` on the cheap
  directions (length, 0/1 values); exact per-element results are judged by Node.
- Not judged on Lair lines yet: `steer_pre`, `steer_post`, `qualifying_items`, `release_pick`, `steers_keep`.
