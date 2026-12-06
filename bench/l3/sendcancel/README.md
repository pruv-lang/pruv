# LMAP-FJ: send cancel and stop-withdraw decision half (Lair send-cancel.ts)

Hand Rust and a Pruv port with the same fns in the same order, judged by Node on the exact Lair lines at
**d4ba65e3** (`src/backend/send-cancel.ts`, l14-436), on both back ends (rs/rust, rs/llvm).

## Pieces

| Lair d4ba65e3 send-cancel.ts | port | entry |
|---|---|---|
| l36 `withdrawStopped` | guard chain; apply code (-1 too-long report, else 1 + 2 pendingAttachments + 4 relocations) | `withdraw_ok(.., states: Vec<i64>) -> bool`, `withdraw_apply(..) -> i64`, `tombstones(has_host, temporary) -> bool` |
| l94 `planEngineRewind` | backward index walk for the previous turn of the slot; plan code `kind * 2 + fresh` | `previous_index(engines, accounts, copied, sent, engine, account, before) -> i64`, `rewind_plan(..) -> i64` |
| l134 `markSteerCut` | UTF-16 units counted from UTF-8 bytes, stop past 20,000 | `steer_cut(message_kind, has_execution, capability, reply: str) -> i64` |
| l141 `markSteerCancelled` | first-index find + flag check | `find_id(ids, skip, id) -> i64`, `steer_cancel(..) -> bool` |
| l156 `sendCancelWay` | way code -1 gone, 0 turn, 1 queued (queue), 2 queued (turn), 3 cut, 4 unconfirmed | `cancel_way(..) -> i64` |
| l174 `titleOf` | one line walk, JS trim set by bytes, 80 UTF-16 units | `title_of(t: str) -> String`, `first_filled(texts) -> i64` |
| l195 `planSentCancel` | masks / indices / codes; `at_least` calls `str_cmp` (LMAPDR-G1); the host rebuilds `next` | `drop_turns`, `turn_files`, `since_cut`, `count_files`, `cut_keep`, `delegations_since`, `proposal_keep`, `keep_not`, `plan_refusal` |
| l288 `markDeliveryCanceled` | membership over one `HashSet<String>` | `id_mask(ids, canceled) -> Vec<i64>` |
| l293 `pruneDeliveryQueue` | status-prefixed codes: [0] or [1, item codes, keep bit per delivery id] | `prune_queue(delivery_ids, item_starts, has_delivery, canceled) -> Vec<i64>` |
| l322 `stillTarget` | field compares | `still_target(..) -> bool` |
| l335 `cancelSent` | refusal codes (0 go, 1 sessionNotFound, 2 savePending, 3 notTarget, 4 tooLong, 5 stop) | `cancel_gate`, `cancel_active` |
| l359 `completeSendCancel` | gate code (-1 silent, 0 go, 2 savePending, 3 notTarget, 6 cancelUnknown); 0 / 7 draftChanged; per delegation 0 / 1 mark / 2 mark + stop | `complete_gate`, `saved_code`, `delegation_step` |
| l421 `afterSendCancel` | report unless closing | `after_report(closing) -> bool` |
| l430 `adoptCancel` | the eight keys as a fixed table | `adopt_key_count() -> i64`, `adopt_key(k) -> String` |

Copied unchanged (with their private fns): `engine_id`, `copied_turn`, `thread_slot` from bench/l3/threadslot (LMAP-DF);
`same`, `same_steer`, `same_send_cancel_target` from bench/l3/turns (LMAP-M). Private helpers (same in hand): `unit_size`,
`units_at_most`, `is_space`, `has_text`, `at_least`, `own`, `gone_set`.

Not ported (host passes answers): `planWithdraw` / `mergeIntoDraft` (run-stop.ts), `usageRowOf` / `addUsageRow`,
`sendCancelTarget`, every `deps` call, `structuredClone` and the session rebuild, `new Date()`, `logLine`, wire texts.
The judge stub (`STUB` in run.py) answers these the same way harness.rs does.

Files: `hand/sendcancel.rs` (hand Rust), `root.pruv` + `pruv.json` (Pruv), `judge.mjs` (Node on the Lair lines),
`harness.rs` (cases + perf), `run.py` (runner).

## Known differences (spec judge)

| id | TS | port | kind |
|---|---|---|---|
| KD-1 | `titleOf` cut at unit 80 inside an astral char keeps a lone high surrogate | drops the whole char; the judge's spec column drops the lone surrogate | accident |

Everything else is intent and matches the TS column. Cases: W withdraw, R rewind, M steer cut, X steer cancelled,
Y way, T title, Q prune / mark, S still target, C cancelSent + completeSendCancel (turn way), P planSentCancel steer
ways, A after, K adopt.

## Contracts

Base cad12150 has no LG-CONTRACT-F, so no branching i64 / `str` fn and no `Vec<String>` element facts in contracts
(LMAPEI-C1 / C2, LMAPDK-C1 / LMAPEI-C3). Codes, guards and masks are pinned by ensures; string membership results
(`find_id`, `id_mask`, `keep_not`, `prune_queue` keep bits, `title_of`) are pinned by cases + mutants.

## How to run

```
PRUVC_RS=<release pruvc> python3 bench/l3/sendcancel/run.py          # structure, cases, mutants, perf
python3 bench/l3/sendcancel/run.py --only cases|mutants|perf [--lair-copy DIR] [--seed N] [--random N] [--rounds N]
bash work/gate/linuxrun.sh -C <checkout> -- 'python3 bench/l3/sendcancel/run.py --only cases --lair-copy <dir in tree>'
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show d4ba65e3:src/backend/send-cancel.ts`), or
`--lair-copy DIR` holding `src/backend/send-cancel.ts`. The range l14-436 (423 lines) is asserted by line number, first
line and sha256 before `lair.ts` is written. Perf is smoke only (Mac).

## Perf (PC Linux, REMEAS-2, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | prune cell=L | 1.927 (1.920-1.939) | over hand in every run |
| rs/rust | since cell=L | 1.199 (1.192-1.238) | over hand in every run |
| rs/rust | title cell=L | 0.806 (0.803-0.813) | at or under hand |
| rs/rust | previous cell=M | 1.015 (1.004-1.037) | over hand in every run |
| rs/llvm | prune cell=L | 1.742 (1.714-1.769) | over hand in every run |
| rs/llvm | since cell=L | 1.206 (1.156-1.258) | over hand in every run |
| rs/llvm | title cell=L | 0.825 (0.816-0.828) | at or under hand |
| rs/llvm | previous cell=M | 1.005 (0.975-1.006) | noise band (over median) |

## Perf (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 8.6-14.1 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | prune cell=L | 1.037 (1.014-1.459) | over hand in every run |
| rs/rust | since cell=L | 0.838 (0.817-0.885) | at or under hand |
| rs/rust | title cell=L | 0.753 (0.751-0.817) | at or under hand |
| rs/rust | previous cell=M | 0.994 (0.947-1.013) | noise band (under median) |
| rs/llvm | prune cell=L | 1.039 (0.963-1.074) | noise band (over median) |
| rs/llvm | since cell=L | 1.226 (1.209-1.338) | over hand in every run |
| rs/llvm | title cell=L | 0.849 (0.810-0.853) | at or under hand |
| rs/llvm | previous cell=M | 1.001 (0.994-1.019) | noise band (over median) |

## Perf (PC Linux, REMEAS-8, K=5)

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 1.1-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | prune cell=L | 1.035 (1.023-1.062) | over hand in every run |
| rs/rust | since cell=L | 0.840 (0.808-0.843) | at or under hand |
| rs/rust | title cell=L | 0.749 (0.746-0.777) | at or under hand |
| rs/rust | previous cell=M | 0.997 (0.995-1.009) | noise band (under median) |
| rs/llvm | prune cell=L | 1.066 (1.049-1.079) | over hand in every run |
| rs/llvm | since cell=L | 1.356 (1.319-1.370) | over hand in every run |
| rs/llvm | title cell=L | 0.843 (0.836-0.850) | at or under hand |
| rs/llvm | previous cell=M | 1.019 (0.944-1.061) | noise band (over median) |
