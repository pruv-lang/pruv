# LMAP-FL — chat copy record allow-lists (Lair `transfer/records.ts`, decision half)

Lair commit `d4ba65e3` (`src/backend/transfer/records.ts`, last touched `c90d44c9`).

| Piece | Lair file:line | Here |
|---|---|---|
| `isString` .. `orNull` checks | `src/backend/transfer/records.ts:11-18` | check codes 1..12 in the spec word; `fn check_ok(spec, kind, member) -> bool` |
| `pick` | `records.ts:21` | `pub fn pick_mask(table, kinds, members) -> Vec<i64>` + `fn pick_ok`, `fn flag`, `fn push_flags` |
| `ENGINE` (`oneOf(ENGINE_IDS)`) | `records.ts:33` | oneOf size 10 in the spec word |
| `ENGINE_IDS` | `src/shared/contracts.ts:472` | `pub fn engine_count() -> i64` (10) |
| `activityItem` | `records.ts:35` | the host's array bit 4 (all activity items) |
| field tables `ATTACHMENT` .. `TURN` | `records.ts:38-58`, `68-85` | `fn field_spec(i)` (216 words over 16 tables) + `fn table_start(t)`, `pub fn table_count()`, `pub fn field_count(t)` |
| `pickEach` | `records.ts:61` | `pub fn pick_each(table, kinds, members) -> Vec<i64>` |
| `transferTurn` | `records.ts:88` | `pub fn turn_plan(turn, execution, delivery, autoContinue kinds / members) -> Vec<i64>` |
| `WORKER_MODE` | `records.ts:119` | `pub fn worker_mode_count() -> i64` (4) |
| delegation tables `TARGET` .. `DELEGATION` | `records.ts:118-161` | same `field_spec` / `table_start` |
| `withTarget` | `records.ts:164` | `fn push_group(a, n, top, kinds, members, acc)` (group flags + keep flag) |
| `transferDelegation` | `records.ts:174` | `pub fn delegation_plan(...) -> Vec<i64>` + `pub fn run_keep(run_ok, contract_ok, times_ok) -> Vec<i64>` |

Tables (index: name, fields): 0 ATTACHMENT 9, 1 EXECUTION 13, 2 TURN_DELIVERY 4, 3 AUTO_CONTINUE 2, 4 STEER 9,
5 STEER_CUT 3, 6 TURN 58, 7 TARGET 4, 8 REQUESTED 5, 9 DIRECT 11, 10 PRIOR_USAGE 5, 11 RUN 22, 12 LAUNCH 2,
13 CONTRACT 4, 14 TIMES 5, 15 DELEGATION 60, each in the TS key order.

Not ported (host): the `unknown` value reads (`Object.entries`, `Object.hasOwn`, `typeof`, `Array.isArray`, the
`activityItem` field reads), `normalizeTurnMemoryFields`, `structuredClone`, building the output objects. The Step 0
redesign list is in the bundle notes (`work/lmapfl/NOTES.md`, not committed).

Files: `hand/xferrecs.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases +
perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner, host, case generator, mutants), `pruv.json`.

## Entries

A record of table `t` comes as two per-field lists (`field_count(t)` long, TS key order):

- `kinds`: 0 absent or `undefined` (own fields only), 1 string, 2 finite number (incl. -0), 3 NaN / ±Infinity,
  4 boolean, 5 object, 6 array, 7 null.
- `members`: oneOf fields the index in the list (-1 none); booleans 1 when `true`; arrays bits 1 all strings, 2 all
  objects, 4 all activity items (empty array = 7); else 0.

Spec word per field = check + 16·required + 32·oneOf size. Results:

- `pick_mask`: `[0, keep flag per field]`, `[-1]` a required field fails (`pick` returns undefined), `[-2]` bad table
  or lengths.
- `pick_each`: concatenated lists, `[element index, keep flag per field]` per kept element; `[-2]` bad table / lengths.
- `turn_plan`: `[0, 58 turn flags, progress default, usage default, 13 execution flags, execution keep, 4 delivery
  flags, delivery keep, 2 autoContinue flags, autoContinue keep]`; `[-1]` = `transfer-invalid-record`; `[-2]` bad
  lengths. Steers, cut and attachments go through `pick_each` / `pick_mask` from the host.
- `delegation_plan`: `[0, 60 flags, 5 requested flags, requested keep, 4 target flags, target keep, 11 direct flags,
  direct keep, 4 target flags, target keep]`; `[-1]` / `[-2]` as above. priorUsage via `pick_each`, runs via
  `pick_mask` on RUN / CONTRACT / TIMES and `run_keep` (kept run indexes).

Contracts pin: the constants exactly (10, 4, 16); `field_count` 0 outside 0..16; absent kind never kept (`check_ok`,
`flag`, `push_flags` per element); a zero check never passes; `pick_mask` / plans: status in {0, -1, -2}, error result
of length 1, success length exactly fields + group slots, flags 0/1; `pick_each` -2 on bad table / lengths; `run_keep`
indexes increasing, in range, each kept run has all three oks, and every run with all three oks is kept (an always-empty
or always-error result fails these).

## Intent / bug / accident

None found that needs a known difference. Checked: `isObject` takes non-plain objects (cannot arrive through JSON
transfer); a `withTarget` target with no required field always picks (ported as is); `oneOf.includes` on non-strings
(member -1, same result); an explicit `undefined` field counts as absent (kind 0, same result); `-0` is a finite number.

## How to run

```
PATH=$HOME/.cargo/bin:$PATH python3 bench/l3/xferrecs/run.py                 # cases, mutants, structure, perf (needs /Users/spica4345/Projects/lair at d4ba65e3)
PATH=$HOME/.cargo/bin:$PATH python3 bench/l3/xferrecs/run.py --only cases    # or mutants / structure / perf
python3 bench/l3/xferrecs/run.py --lair-copy DIR    # DIR holds src/backend/transfer/records.ts and src/shared/contracts.ts at d4ba65e3
```

`run.py` asserts each copied block (records.ts 7-36, 38-58, 60-66, 67-115, 117-203 and contracts.ts 472) occurs exactly
once, writes `work/lair/records.ts` (ENGINE_IDS + a no-op `normalizeTurnMemoryFields` + the blocks), runs `judge.mjs`,
and compares every case on rs/rust and rs/llvm. On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> --
'python3 bench/l3/xferrecs/run.py --only cases --lair-copy <copy>'` (exit 90–93 = no lane, run on the Mac).

## Results (2026-12-05, Mac)

- Cases: 6,082 (3,000 random turns + 3,000 random delegations + edge records) + 18 guard lines, 9,220 distinct
  harness calls, 0 unexplained differences on rs/rust and rs/llvm. 1,760 cases end in `ERR`. Nested parts reached:
  steers 643, attachments 871, runs 382, launches 322, priorUsage 549, execution 524, cut 353, requested 812, direct
  611, target 496, contract 382.
- Mutants: 19, all killed (18 by cases, `run_keep_times` rejected by the verifier, `invariant_preserved`).
- Structure vs hand: 0 (same 16 fns; per fn the same loops, pushes and helper calls).

Perf, smoke, loaded (Mac 1-min load 6.79, 9 rounds, median ns; ratio Pruv / hand):

| Cell | rs/rust ratio | rs/rust allocs (Pruv / hand) | rs/llvm ratio |
|---|---|---|---|
| `pick_each` L 100,000 attachments | 1.011 | 19 / 19 | 0.096 |
| `turn_plan` M 1,000 chats × 200 turns | 1.063 | 1,180,260 / 1,180,260 | 0.202 |
| `run_keep` L 100,000 runs | 0.982 | 16 / 16 | 1.195 |

Smoke only, owed to REMEAS-n: rs/rust `pick_each` 1.011, rs/rust `turn_plan` 1.063, rs/llvm `run_keep` 1.195. No cell
is at 1.5x or more. The rs/llvm 0.1–0.2x cells are likely the 216-word `field_spec` array, which the hand rebuilds per
call and rs/llvm keeps as a constant.

## Perf (PC Linux, REMEAS-4, K=5)

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 1.5-4.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick_each L 100,000 attachments | 0.985 (0.968-1.016) | noise band (under median) |
| rs/rust | turn_plan M 1,000 chats x 200 turns | 0.983 (0.954-1.555) | noise band (under median) |
| rs/rust | run_keep L 100,000 runs | 0.969 (0.863-1.023) | noise band (under median) |
| rs/llvm | pick_each L 100,000 attachments | 0.213 (0.212-0.218) | at or under hand |
| rs/llvm | turn_plan M 1,000 chats x 200 turns | 0.131 (0.130-0.135) | at or under hand |
| rs/llvm | run_keep L 100,000 runs | 0.936 (0.859-0.994) | at or under hand |
