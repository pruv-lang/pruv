# LMAP-XV — chat copy record allow-lists (Lair `transfer/records.ts`, decision half)

Lair commit `dc75b4738` (`src/backend/transfer/records.ts`; since the first port, LMAP-FL, `TURN_FIELDS` gained
`autoCompactions` and `DELEGATION_FIELDS` gained `startChoice`, so a turn / delegation now keeps them).

| Piece | Lair file:line | Here (hand Rust and Pruv, same names) |
|---|---|---|
| `isString` .. `orNull` checks | `records.ts:11-18` | `enum Check`, `fn check_ok(check, &FieldVal) -> bool` |
| `pick` | `records.ts:21` | `pick_mask(t, fields) -> Option<Vec<bool>>`, `pick_ok`, `flag`, `keep_flags` |
| `ENGINE_IDS` | `src/shared/contracts.ts:466` | `engine_count()` (10), `OneOf(10)` |
| `activityItem` | `records.ts:35` | the host's `FieldVal.all_act` |
| field tables | `records.ts:38-58`, `68-85`, `118-161` | `enum Table`, one `<table>_spec(i) -> Spec` per table, `field_spec(t, i)`, `field_count(t)` |
| `pickEach` | `records.ts:61` | `pick_each(t, fields) -> Vec<Kept { index, keep }>` |
| `transferTurn` | `records.ts:88` | `turn_plan(turn, execution, delivery, auto_continue) -> TurnPlan` |
| `WORKER_MODE` | `records.ts:119` | `worker_mode_count()` (4) |
| `withTarget` | `records.ts:164` | `group(t, fields, top) -> Group { keep, flags }` |
| `transferDelegation` | `records.ts:174` | `delegation_plan(..) -> DelegationPlan`, `run_keep(..) -> Vec<usize>` |

Fields per table: Attachment 9, Execution 13, TurnDelivery 4, AutoContinue 2, Steer 9, SteerCut 3, Turn 59, Target 4,
Requested 5, Direct 11, PriorUsage 5, Run 22, Launch 2, Contract 4, Times 5, Delegation 61, each in the TS key order.

Not ported (host): the `unknown` value reads (`Object.entries`, `Object.hasOwn`, `typeof`, `Array.isArray`, the
`activityItem` field reads), `normalizeTurnMemoryFields`, `structuredClone`, building the output objects.

Files: `hand/xferrecs.rs` (hand Rust, written first), `root.pruv` (the port), `harness.rs` (cases + perf; the only place
with text packets), `judge.mjs` (Node judge), `run.py` (runner, host, case generator, mutants), `pruv.json`. No Lair
source is committed: `run.py` reads line ranges of the pinned files at run time (file digest and first lines checked).

## Entries

A record of table `t` is `field_count(t)` values of `FieldVal` in TS key order:

- `kind`: `Absent` (missing or `undefined`, own fields only), `Str`, `Num` (finite, incl. -0), `NonFinite`, `Bool`,
  `Obj`, `Arr`, `Null`.
- `one_of`: a string's index in the field's `oneOf` list, else `None`. `is_true`: the value is `true`.
  `all_str` / `all_obj` / `all_act`: every element of an array is a string / object / activity item (empty: all three).

`pick_mask`, `turn_plan` and `delegation_plan` take exactly one record per argument; that length is the caller's
precondition (a contract cannot call `field_count`, `type/call_in_contract`). `pick_each` takes the records flat,
row-major. `None` from `pick_mask` and `valid == false` from a plan are `transfer-invalid-record` / `undefined`.

## Structure vs hand

0 differences (`run.py --only structure`: same fns in the same order; per fn the same loops, pushes and helper calls).

Language gaps seen (shape kept, not worked around):

- A fixed array holds scalars only, so the tables are `match` arms (hand Rust uses the same `match`).
- `TurnPlan.valid` + `Group { keep, flags }` instead of `Option<TurnPlan>` / `Option<Vec<bool>>`: an `Option<Vec<_>>`
  field in an entry result is `type/entry_signature` (LMAPPLAN135-G1).

## Contracts

The constants exactly (10, 4, 16); `field_count` in 2..61; an absent value never passes a check, is never flagged and
never kept by `keep_flags`; a group is not kept without its outer flag; a valid plan has one flag per input value and an
invalid one keeps no group; `run_keep` returns increasing in-range indexes with all three oks, and every such run.

## Intent / bug / accident

None found that needs a known difference. Checked: `isObject` takes non-plain objects (cannot arrive through JSON
transfer); a `withTarget` target with no required field always picks (ported as is); `oneOf.includes` on non-strings
(`one_of` None, same result); an explicit `undefined` field counts as absent; `-0` is a finite number.

## How to run

```
python3 bench/l3/xferrecs/run.py                 # cases, mutants, structure, perf
python3 bench/l3/xferrecs/run.py --only cases    # or mutants / structure / perf
python3 bench/l3/xferrecs/run.py --lair-copy DIR # DIR holds src/backend/transfer/records.ts and src/shared/contracts.ts at dc75b4738
```

## Results (2026-12-10)

- Cases: 7,602 (1,520 fixed, 82 boundary, 6,000 random, seed 1) + 12 guard lines, 0 unexplained differences on rs/rust
  and rs/llvm. Lone surrogates stay in the host (only kinds cross the entry).
- Mutants: 23, all killed (3 rejected by the verifier).
- Structure vs hand: 0.

Perf smoke (PC Linux, compiler main 0ff2533, load 6-7, median of 5 alternating pairs x 9 rounds; Pruv / hand):

| Cell | rs/rust time | allocs, peak heap | rs/llvm time | allocs | peak heap |
|---|---|---|---|---|---|
| `pick_each` L 100,000 attachments | 0.456 | equal | 1.158 | 1.00 | 5.19 |
| `turn_plan` M 1,000 chats x 200 turns | 0.438 | equal | 0.847 | 2.02 | 7.04 |
| `run_keep` L 100,000 runs | 1.035 | equal | 0.998 | equal | equal |

The rs/llvm memory cost is the per-call view Vec the binding builds for each `Vec<FieldVal>` parameter.
