# LMAP-CY: delegation result delivery predicates (Lair @ a5814a70)

The pure predicates of Lair's `src/backend/delivery-queue.ts` that decide whether a delegation / child result is still
owed to the model, whether a request start is quiet toward the parent chat, and whether the request may read more
(app action tools), with the two callees `deliveryPending` (`src/backend/run-record.ts`) and `isAcpEngine`
(`src/logic/engines.ts`, over the `ACP_ENGINE_IDS` table). Hand Rust first (`hand/dqpreds.rs`), Pruv in the same
structure (`root.pruv`), contracts pin the values. Node runs the Lair lines as the judge.

## Pieces (Lair commit a5814a70)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/run-record.ts` `deliveryPending` | 37-42 | `delivery_pending(canceled, delivered, corrected, correction_delivered)` |
| `src/shared/contracts.ts` `ENGINE_IDS`, `ACP_ENGINE_IDS` | 472-473 | `acp_engine_id(k)`, `acp_engine_count()` (LMAPAL-G2) |
| `src/logic/engines.ts` `isAcpEngine` | 7-9 | `is_acp_engine(engine)` |
| `src/backend/delivery-queue.ts` `appActionToolsOn` | 60-67 | `app_action_tools_on(on, temporary, settings_assistant, run_as, engine)` |
| same file, `canReadMoreOn` | 69-77 | `can_read_more_on(.., engine, codex_reach)` |
| (shared walks) | | `find_id`, `turn_flag_some`, `delivery_all` (private) |
| same file, `quietStart` | 94-105 | `quiet_start(t_*, d_id, d_turn, spec_no_parent, q_no_parent, q_off, q_ids)` |
| same file, `fromParent` | 107-116 | `from_parent(parent, t_from_*, from_via, from_session, from_chain)` |
| same file, `childQuiet` | 118-134 | `child_quiet(parent, t_*, d_*, spec flags, q_continuation, q_off, q_ids, from)` |
| same file, `clearsOnSteer` | 136-139 | `clears_on_steer(parent, t_from_*, from)` |
| same file, `childResultOf` | 141-144 | the first-index walk inside `undelivered` |
| same file, `undelivered` | 166-172 | `undelivered(c_*, d_*, t_status, s_*, id)` |
| same file, `delegationUndelivered` | 174-177 | `delegation_undelivered(status, restart_notice, canceled, delivered, corrected, correction_delivered, in_flight)` |
| same file, `steerLive` | 179-182 | `steer_live(status)` |
| same file, `inFlightDelivery` | 184-187 | `in_flight_delivery(t_status, s_turn, s_status, s_off, s_ids, id)` |

The judge runs 101 lines in 7 pieces, each asserted once against the file at a5814a70. Not ported (host):
`readTurnDelivery`, `readTurnPart`, `queueDelivery`, `childResultOf` as an object getter, `markDeliveredAny`,
`editQueuedItem`, `composeDelivery`, `deliveryBlock`, `codexAppToolsReach`, `codexReadOnly`. The judge's only non-Lair
lines are the stubs of the last two, which answer the case's `reach` (the port's `codex_reach`). Callers for context:
`src/backend/restart-blockers.ts:77-100`, `src/backend/service.ts`.

Port notes (codes in the hand file head):
- Records come as per-field columns (LMAPAM-P1): turns `t_id`, `t_status`, `t_no_parent`, `t_from_via`,
  `t_from_session`, `t_from_chain` (`''` unless via is ai); delegations `d_id`, `d_turn`, `d_status`,
  `d_restart_notice`, `d_canceled`, `d_delivered` (`Boolean(deliveredTurnId)`), `d_corrected`
  (`correctedAt !== undefined`), `d_correction_delivered`; child results `c_id`, `c_delivered`, `c_dropped`; queue
  items `q_no_parent`, `q_continuation`. Nested `delivery` id lists (queue items, steers) are one flat id list split by
  n+1 offsets; steers are one flat list with the owning turn index `s_turn`.
- Engine is the `ENGINE_IDS` position, -1 for `undefined` or any string that is no id; status unions are codes.
- `session.parent?.sessionId` is `Option<String>` (`Some("")` for a parent with an empty id, as the TS object is
  truthy); `from` is a via code plus `Option<String>` session / chain (Some only for ai).
- Absent arrays (`delegations`, `childResults`, `steers`, `fromQueue`, `delivery`) are empty: every function answers
  the same for absent and `[]`.
- `find` keeps the first match, so duplicate ids answer like the TS.
- No known differences (no KD rows, no spec judge): every compare is exact string equality on ids.

Contracts (z3) pin the exact results of the scalar entries (`delivery_pending`, `is_acp_engine` = codes 4..9,
`app_action_tools_on`, `can_read_more_on`, `delegation_undelivered`, `steer_live` = codes 0..2) and the boundary
values of the walks: no parent gives `child_quiet` false and `clears_on_steer` true, `from_parent` false off ai,
an empty queue gives `quiet_start == spec_no_parent` and `child_quiet` true when not from the parent, a continuation
item gives `child_quiet` false, no steers / all delivered steers / no live turn give `in_flight_delivery` false, no
child results with no delegations (or all running, or all canceled) give `undelivered` false.

## Run

```
python3 bench/l3/dqpreds/run.py                  # structure + cases + mutants + perf
python3 bench/l3/dqpreds/run.py --only cases     # judged cases on rs/rust and rs/llvm
python3 bench/l3/dqpreds/run.py --only mutants
python3 bench/l3/dqpreds/run.py --only perf [--rounds 7] [--cells 50:20:10000,2000:500:100000]
```

`PRUVC_RS` picks the compiler. `cases` needs Node 26 and the Lair checkout (`git show a5814a70:...`), or
`--lair-copy DIR` holding the four `src/` files at a5814a70. On the PC Linux lane:
`work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/dqpreds/run.py --only cases --lair-copy <copy>'`.

## Results (2026-12-05)

- Structure: 17 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases (PC Linux lane and Mac, seed 1, 4000 random): 7366 cases (C 1, A 773, P 2073, W 4519), 0 unexplained
  differences on rs/rust and rs/llvm, hand and Pruv. No KD rows.
- Mutants 15/15 killed: 10 rejected by the verifier (`acp_table`, `tools_grok`, `read_codex`, `pending_corrected`,
  `undeliv_interrupted`, `steer_stopping`, `inflight_delivered`, `quiet_empty_item`, `child_continuation`,
  `child_empty_queue`), 5 by cases (`quiet_flag` 707, `from_chain` 269, `from_session` 874, `undeliv_child_dropped`
  1774, `find_last` 2119).

## Perf (smoke, loaded)

One 5-round smoke on the Mac at load 41 (not counted; counted numbers come from REMEAS-n). M = 50 turns /
20 delegations / 10,000 calls, L = 2,000 turns / 500 delegations / 100,000 calls, UUID ids. Ratio = Pruv / hand,
allocations 0/0 on every cell.

| cell | rs/rust | rs/llvm |
|---|---|---|
| undelivered M | 1.020 | 1.578 |
| undelivered L | 1.357 | 1.388 |
| child_quiet M | 0.822 | 1.183 |
| child_quiet L | 0.787 | 0.832 |

rs/llvm `undelivered` M is over 1.5x while the same source on rs/rust is 1.02: the cell is the id compares
(`string_eq` over `c_id` / `d_id` / steer ids), cites LMAPBZ-P1, off the gate. The other cells are smoke only,
counted in REMEAS-n.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | undelivered turns=50 | 1.302 (1.273-1.331) | over hand in every run |
| rs/rust | child_quiet turns=50 | 0.977 (0.974-0.980) | at or under hand |
| rs/rust | undelivered turns=2000 | 1.462 (1.413-1.467) | over hand in every run |
| rs/rust | child_quiet turns=2000 | 0.978 (0.962-0.989) | at or under hand |
| rs/llvm | undelivered turns=50 | 1.304 (1.289-1.319) | over hand in every run |
| rs/llvm | child_quiet turns=50 | 0.968 (0.960-0.984) | at or under hand |
| rs/llvm | undelivered turns=2000 | 1.303 (1.295-1.311) | over hand in every run |
| rs/llvm | child_quiet turns=2000 | 0.967 (0.965-1.008) | noise band (under median) |
