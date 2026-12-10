# LMAP-YX: delegation result delivery predicates (Lair @ dc75b4738)

The pure predicates of Lair's `src/backend/delivery-queue.ts` that decide whether a delegation / child result is still
owed to the model, whether a request start is quiet toward the parent chat, and whether the request may read more
(app action tools), with the callees `deliveryPending` (`src/backend/run-record.ts`), `isAcpEngine`
(`src/logic/engines.ts`) and `codexReadOnly` (`src/backend/codex-app-server.ts`). Hand Rust first (`hand/dqpreds.rs`),
Pruv in the same structure (`root.pruv`), contracts pin the values. Node runs the Lair lines as the judge.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/run-record.ts` `deliveryPending` | 45-51 | `delivery_pending(item: ref Delegation)` |
| `src/shared/contracts.ts` `ENGINE_IDS`, `ACP_ENGINE_IDS` | 466-467 | `enum Engine` |
| `src/logic/engines.ts` `isAcpEngine` | 7-9 | `is_acp_engine(engine: Engine)` |
| `src/backend/delivery-queue.ts` `appActionToolsOn` | 60-67 | `app_action_tools_on(on, owner: Owner, engine: Option<Engine>)` |
| `src/backend/codex-app-server.ts` `codexReadOnly` | 66 | `codex_read_only(mode: Option<String>)` |
| `delivery-queue.ts` `canReadMoreOn` | 69-79 | `can_read_more_on(on, owner, engine, mode, codex_reach)` |
| (shared walks) | | `has_id` (private) |
| same file, `childResultOf` | 142-145 | `find_child(children, id) -> Option<usize>` (private) |
| (shared walks) | | `find_delegation -> Option<usize>`, `turn_flag_some`, `delivery_all` (private) |
| same file, `quietStart` | 96-107 | `quiet_start(turns, delegations, spec: Spec, queue)` |
| same file, `fromParent` | 109-118 | `from_parent(parent, turns, from: Option<SentFrom>)` |
| same file, `childQuiet` | 120-135 | `child_quiet(parent, turns, delegations, spec, queue, from)` |
| same file, `clearsOnSteer` | 137-140 | `clears_on_steer(parent, turns, from)` |
| same file, `undelivered` | 168-174 | `undelivered(children, delegations, turns, id)` |
| same file, `delegationUndelivered` | 176-179 | `delegation_undelivered(item: ref Delegation, in_flight)` |
| same file, `steerLive` | 181-184 | `steer_live(status: TurnStatus)` |
| same file, `inFlightDelivery` | 186-189 | `in_flight_delivery(turns, id)` |

Structure: 18 fns on both sides, same names, same order (`run.py` checks it; difference 0). The judge cuts 10 line
ranges from the pinned files and checks each by sha256; no Lair text is committed. Not ported (host):
`readTurnDelivery`, `readTurnPart`, `queueDelivery`, `markDeliveredAny`, `editQueuedItem`, `composeDelivery`,
`deliveryBlock`, `codexAppToolsReach` (the judge's only stub; it answers the case's `reach`, the port's `codex_reach`).
Callers for context: `src/backend/restart-blockers.ts:61`, `src/backend/engine-run.ts:201`, `src/backend/service.ts`.

## Port notes: host mapping

- Records: `Turn { id, status, no_parent_report, sent_from: Option<SentFrom>, steers: Vec<Steer> }`,
  `Steer { status, delivery }`, `Delegation { id, turn_id, status, restart_notice, canceled, delivered, corrected,
  correction_delivered }`, `ChildResult { id, delivered, dropped }`, `Queued { no_parent_report, parent_report,
  continuation, delivery }`, `Spec`, `Owner`.
- `engine`: `None` for `undefined` or any string that is no engine id (every judged fn answers the same for both).
- `Via`: `'ai'` is `Ai`, every other via is `Other`. `TurnStatus`: `running`, `waiting-approval`, `stopping`, every
  other member `Other`. `SteerStatus`: `delivered`, else `Other`. `DelegationStatus`: `running`, `interrupted`, else
  `Other`.
- `delivered` = `Boolean(deliveredTurnId)`, `corrected` = `correctedAt !== undefined`, `correction_delivered` =
  `correctionDeliveredTurnId !== undefined`, `parent_report` = `item.parentReport === true`, `continuation`,
  `recovery`, `auto_continue` = truthiness, `dropped` = `Boolean(droppedAt)`.
- `session.parent?.sessionId` is `Option<String>` (`Some("")` for a parent with an empty id, as the TS object is
  truthy). `fromParent` compares chain ids as JS `===`: two absent ids are equal.
- Absent arrays (`delegations`, `childResults`, `steers`, `fromQueue`, `delivery`) are empty.
- `find` keeps the first match, so duplicate ids answer like the TS. No known differences. Lone surrogates cannot
  cross the UTF-8 boundary and stay host-side.

Contracts (z3, rs/rust and rs/llvm) pin the exact results of `delivery_pending`, `is_acp_engine`,
`delegation_undelivered`, `steer_live` and the boundaries: `None` engine / flags off give false, `None` mode is not
read-only, `find_*` indices are in range, an empty queue gives `quiet_start == spec.no_parent_report`, no parent gives
`child_quiet` false and `clears_on_steer` true, `from_parent` false without parent or origin, no turns give
`in_flight_delivery` false, no children and no delegations give `undelivered` false. `string_eq` stays out of
contracts (LMAPBZ-C1), so the read-only engine line is pinned by cases.

## Run

```
python3 bench/l3/dqpreds/run.py                  # structure + cases + mutants + perf
python3 bench/l3/dqpreds/run.py --only cases     # judged cases on rs/rust and rs/llvm
python3 bench/l3/dqpreds/run.py --only mutants
python3 bench/l3/dqpreds/run.py --only perf [--rounds 7] [--cells 50:20:10000,2000:500:100000]
```

`PRUVC_RS` picks the compiler. `cases` needs Node 26 and the Lair checkout (`LAIR_REPO`, default `~/Projects/lair`),
or `--lair-copy DIR` holding the five `src/` files at dc75b4738.

## Results (2026-12-10, tree f0b397cf + LMAP-YX)

- Cases (Mac, seed 1): 11479 = 6192 boundary + 1287 fixed (control characters / quotes / U+2028 / U+2029 / U+FEFF /
  empty text in every text field, empty and absent lists, absent chain ids, flag-only records) + 4000 random;
  0 unexplained differences on rs/rust and rs/llvm, hand and Pruv.
- Mutants 20/20 killed: 5 rejected by the verifier (`acp_table`, `pending_corrected`, `undeliv_interrupted`,
  `steer_stopping`, `quiet_empty_item`), 15 by cases.

## Perf (smoke, PC Linux, loaded, 7 alternating rounds)

M = 50 turns / 20 delegations / 10,000 calls, L = 2,000 turns / 500 delegations / 100,000 calls. Ratio = Pruv / hand.
All cells walk `Vec<Turn>` with String fields. Peak heap is equal on every cell; max RSS is within 1.001x.

| cell | rs/rust time | rs/llvm time | rs/llvm allocs in calls (hand 0) |
|---|---|---|---|
| undelivered M | 2.093 | 6.358 | 65,799 |
| child_quiet M | 1.343 | 9.223 | 730,000 |
| undelivered L | 2.373 | 9.794 | 24,904,372 |
| child_quiet L | 1.651 | 11.672 | 151,600,000 |

rs/rust: the generated pub entry checks every record's String lengths on each call (LMAPYV-P1). rs/llvm: the
bindings' host view collects a new Vec for each record's nested `steers` / `delivery` list on each call. GAPS rows
LMAPYX-P1..P9.

## History: the a5814a70 column-shape port (LMAP-CY)

These numbers belong to the earlier port (per-field columns, i64 codes) and do not apply to the current code.

### Results (2026-12-05)

- Structure: 17 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases (PC Linux lane and Mac, seed 1, 4000 random): 7366 cases (C 1, A 773, P 2073, W 4519), 0 unexplained
  differences on rs/rust and rs/llvm, hand and Pruv. No KD rows.
- Mutants 15/15 killed: 10 rejected by the verifier (`acp_table`, `tools_grok`, `read_codex`, `pending_corrected`,
  `undeliv_interrupted`, `steer_stopping`, `inflight_delivered`, `quiet_empty_item`, `child_continuation`,
  `child_empty_queue`), 5 by cases (`quiet_flag` 707, `from_chain` 269, `from_session` 874, `undeliv_child_dropped`
  1774, `find_last` 2119).

### Perf (smoke, loaded)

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

### Perf (PC Linux, REMEAS-2, K=5)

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
