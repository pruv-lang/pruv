# LMAP-NW — delegation delivery batches (Lair `delivery-batch.ts`)

Lair commit `ec8f9b03`. The decision ladders only; the host keeps the Session / Turn / Delegation objects, timers,
microtasks, callbacks, `composeDelivery`, `childResultOf`, `queueDelivery` and every record write.

| Piece | Lair file:line (`src/backend/delegation/delivery-batch.ts`) | Here | Judged on Lair lines |
|---|---|---|---|
| `steerDeliveries` gate before `composeDelivery` | 40-56 | `steer_pre` (0 go on, 1..9 the stop reason) | yes (case P) |
| `steerDeliveries` after `composeDelivery` | 60-62 | `steer_post` (0 send, 10 none included, 11 Codex over 2 MiB) | yes (case P) |
| `steerDeliveries` item filter | 48-52 | `qualifying_items` (host flags per queue item and per id) | yes (case P) |
| `steerDeliveries` queue rewrite | 66-72 | `queue_rewrite` | yes (case Q, wrapped as `steerQueue`) |
| `acceptSteeredDelivery` queue rewrite | 126-132 | `accept_rewrite` | yes (case R, wrapped as `acceptQueue`) |
| `holdUnconfirmedSteers` | 143-150 | `hold_steers` | yes (case H, the whole function) |
| `releaseSteers` step status | 171-177 | `release_pick` | yes (case X) |
| `releaseSteers` surviving steers | 180-184 | `steers_keep` | yes (case X) |
| `waitingOf` | 215-217 | `waiting_of` | yes (case S) |
| `queueReady` | 273-286 | `ready_verdict` | yes (case S) |
| `queue` | 293-307 | `queue_ended`, `queue_hold`, `announce_fresh` | yes (case S) |
| `runEnded` | 238-246 | `run_end_path` | yes (case S) |
| `arm` | 333-341 | `timer_delay` | yes (case S) |
| `expire` | 344-354 | `expire_verdict` | yes (case S) |
| `afterQueued` | 327-331 | `drain_after` | yes (case S) |

Case S drives the exact `DeliveryBatches` class lines 214-355 (`settle`, `runEnded`, `expire`) with stub deps; `harness.rs`
runs the same host glue on both lanes and compares `calls|queue|waits|timers`.

Case P runs `steerDeliveries` in full (39-84, with constants at 15-16). The Rust host calls
`steer_pre` with a non-limiting queue/engine to get the early service verdict. If that passes, the host
feeds queue flags and scripted per-id answers to `qualifying_items`, then calls `steer_pre` with the actual
qualifying count, engine and steer count. The scripted compose response feeds its included count and UTF-8
byte length to `steer_post`. A send verdict runs the existing `queue_rewrite`, attempts save, then on
success records changed and sends the composed payload. The trace includes short-circuited lookups, compose
input, save and send payloads, final queue shape and steer count.

Case X runs `releaseSteers` in full (165-193). The host looks up each step on the original turn and uses
`release_pick` to decide which steps call restore and release the claim, in step order. It passes step
membership to `steers_keep` for each affected turn. It propagates the restored queue to both session
objects and, when a distinct live session exists, attempts to save it. The trace includes callbacks,
surviving steer lists, restored queue ids and the remaining chain length.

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

| Entry | Inputs | Output |
|---|---|---|
| `steer_pre` | Seven scalar gate flags, qualifying count, engine (0 default/Codex, 1 Claude, 2 other), current steer count | 0 compose; 1 missing session, 2 closing, 3 storage blocked, 4 preparing, 5 missing target, 6 aborted, 7 budget halted, 8 empty selection, 9 Claude limit |
| `qualifying_items` | State (0 pending, 1 held), delivery/text/attachment flags, raw cumulative ends, child-result and budget-match flags per id | 0/1 per item; ends clamp to the flat id length and the previous effective end; missing delegations pass the budget check |
| `steer_post` | Engine, included count, UTF-8 byte length | 0 send, 10 empty included list, 11 Codex over 2 MiB |
| `release_pick` | Status per step (−1 missing, 0 sending, 1 accepted, 2 delivered, 3 unknown, 4 stopped) | 1 for sending, 0 otherwise |
| `steers_keep` | 0/1 step membership per steer | 0/1 keep flags followed by the kept count; zero deletes the list |

The five entries impose only length/range preconditions.

## Run

`python3 run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]`. The Lair lines are
hash-asserted piece by piece and passed through Node's `stripTypeScriptTypes`. The constructor parameter property is
spelled out after hashing. The runner defaults to the bundled Lair copy and falls back to `git show` if it is missing.
Lanes: rs/rust and rs/llvm. Perf is smoke only (counted perf is REMEAS-n's job).

The default seed and random count give 30,029 cases. The existing prefix contains S 20,000 and Q/R/H
2,000 each. The appended cases contain P 2,021 (21 boundaries, 2,000 random) and X 2,008
(8 boundaries, 2,000 random), with both boundary sets before the new random cases.
The ten added mutants run on both backends.

## Known differences and gaps

- LMAPKF-C1: no per-element `forall` on the ids of an entry (`ends` are clamped at run time); the fold completeness is
  judged by Node, not proved.
- LMAPJE-P1 / LMAPKR-P1 / LMAPJP-P1 (GAPS rows named in the brief): the flag-array entries keep `ensures` on the cheap
  directions (length, 0/1 values); exact per-element results are judged by Node.
- LMAPNW-J1 is covered by P and X. The fake callees model budget/child answers, composition, restore and
  storage callbacks. The comparison covers the five decisions and observable host effects, with UUIDs,
  wall-clock timestamps, and the effects inside the real dependency implementations outside its scope.
