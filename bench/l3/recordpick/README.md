# LMAP-DQ — session view record pick (Lair `session-record-view.ts`)

Lair commit `74dc1179`.

| Piece | Lair file:line | Here |
|---|---|---|
| `timeOf` | `src/backend/session-record-view.ts:15` | `pub fn time_of(present: i64, at: str) -> i64` (`ms_from_iso` of `bench/l3/lib/isotime.pruv`, LG-TIME-F) |
| `pickDelegations` | `src/backend/session-record-view.ts:22` | `pub fn pick_delegations(...) -> Vec<i64>` |
| `pickCompactions` | `src/backend/session-record-view.ts:50` | `pub fn pick_compactions(...) -> Vec<i64>` |
| `readRecordScope` (anchor check) | `src/backend/session-record-view.ts:71` | `pub fn anchor_ok(a: str, b: str) -> i64` + `fn anchor_item_ok`, `fn utf16_len` |
| `pickRecords` (anchor lookup, `from <= to`, shown + range) | `src/backend/session-record-view.ts:85` | `pub fn anchor_range(all_turn_ids, a, b) -> i64` + `fn find_index`; the range is the `range` param of both picks |
| `RECORD_VIEW_RECENT_RESULTS` | `src/shared/turn-diff.ts:31` | `pub fn recent_results() -> i64` (3) |
| `RESULT_AREA_MODES` | `src/shared/turn-diff.ts:33` | `pub fn result_area_mode(k) -> i64` (research 1, generate 2, check 3) |

Code fns: `status_running()` 1, `status_completed()` 2 (other statuses: any other code), `kind_summary()` 1.

Not ported: `slimDelegations`, `slimCompactions`, `recordsOfTurns` (copies / deletes / text slicing on host records), the
`hasPendingApproval` callback (the host passes its answer per delegation), the `unknown` shape checks of
`readRecordScope` and the `{ delegations, compactions, counts }` record (the host builds it from the index lists; counts
are their lengths).

Files: `hand/recordpick.rs` (hand Rust, written first; `iso_parse` / `digits` / `days_from_civil` copied unchanged from
`bench/l3/isotime/hand/isotime.rs`), `root.pruv` (the port, same structure; `mod isotime` from `../lib`), `harness.rs`
(cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

Records are per-field lists (LMAPAM-P1), one element per record in the session's order; the picks return indices into
them, increasing.

- `range`: `anchor_range(all_turn_ids, a, b)` = `from * 2^32 + to` (first index of each id, `findIndex`), or -1 when an
  id is missing, `from > to`, or there is no anchor. The picks add `all_turn_ids[from..=to]` to the visible set from the
  borrowed list (no concatenated `[...shown, ...slice]`). Signature change vs the brief: both picks take `all_turn_ids`
  and `range` for this.
- `pick_delegations`: `item_turn_id`, `item_id`; flags `origin_direct` (`origin === 'direct'`), `undelivered`
  (`!deliveredTurnId`), `correction_pending` (`Boolean(correctedAt) && !correctionDeliveredTurnId`), `apply_scheduled`
  (`mainApply?.state === 'scheduled'`), `pending_approval` (the host's `hasPendingApproval(id)`), `has_result`
  (`result !== undefined || archived?.result`); codes `status`, `mode`; `completed_ms` = `time_of(present, completedAt)`;
  `pointed_ids` = the queue entries' `delivery` ids plus, for every visible turn (shown + range, as the TS gets them),
  its `delivery.delegationIds` and its steers' `delivery` ids.
- `pick_compactions`: `after_turn_id` + `has_after`, `covers_turn_id` + `has_covers`, `status`, `kind`, `restart`
  (truthy), `completed_ms`.
- `anchor_ok(a, b)`: 1 when both are non-empty and at most 200 UTF-16 units (counted from UTF-8 bytes: one unit per
  non-continuation byte, two for a 4-byte lead).

Local sets / maps: `visible`, `pointed` are `HashSet<String>` (LG-SET-1), `position` is a `HashMap<String, i64>` read
by `map_get` only (no `map_contains`), keys owned copies (`own()` = hand's `to_owned()`). The 3 recent results are three
indices kept in one walk (strict `>` = the stable sort's tie order), and a delegation is kept when its id equals one of
theirs (the TS `recent` is a Set of ids, so a duplicate id is kept too).

Contracts pin: lengths of the per-field lists equal; results increasing, in range, at most n; every direct / running /
undelivered / correction / apply / pending delegation is in the result; for compactions the last index is always in a
non-empty result and every running or after-less one is in it (an always-empty result fails all of these).
`time_of` pins missing / empty -> `i64::MIN`; `anchor_ok` pins empty -> 0 and short (<= 100 bytes) -> 1;
`anchor_range` pins -1 or `from <= to < len`.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `Date.parse` accepts non-ISO texts (`Jan 1 2026`, RFC 2822, `2026-01-01 00:00:02Z`, `+002026-…`, one-digit fractions, no seconds) | only the ISO forms `toISOString` writes (+ date-only / offset forms): `ms_from_iso`; spec judge `isoParse` = the isotime regex gate before `Date.parse` | intent (stored stamps are `toISOString`) |
| KD-2 | `item.completedAt &&` truthiness: a present but unparseable stamp counts as present — it can take a top-3 recent slot at -Infinity, and in `pickCompactions` the first such record becomes `latest` when no stamp parses | the host passes only `completed_ms`; unparseable = missing (`timeOf(..) !== -Infinity` in the spec judge) | accident |

`spec_1.ts` is the Lair copy with KD-1, `spec.ts` with KD-1 and KD-2; run.py counts the cases where `ts != spec_1`
(KD-1) and `spec_1 != spec` (KD-2) and compares both lanes against `spec`. Input domain: no lone surrogates (UTF-8
strings); `shown` is a subset of `allTurns` (given as indices).

## How to run

```
python3 bench/l3/recordpick/run.py                    # cases, mutants, structure, perf (needs /Users/spica4345/Projects/lair at 74dc1179)
python3 bench/l3/recordpick/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/recordpick/run.py --lair-copy DIR    # DIR/src/backend/session-record-view.ts as it is at 74dc1179
```

On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/recordpick/run.py --only cases
--lair-copy <copy>'` (exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`; `--lib ../lib` for `isotime`. `run.py` asserts each TS block (LMAP-O form) occurs
exactly once in the source, writes `work/lair/record.ts` (+ the two constants and an export of `timeOf`), `spec_1.ts`,
`spec.ts`, runs `judge.mjs` with `TZ=UTC` and compares every case line on rs/rust and rs/llvm.

## Results (2026-12-05, Mac, PC lane busy)

- Cases: 4,558 (348 `T`, 196 `A`, 4,014 `R` incl. edge records), 0 unexplained differences on rs/rust and rs/llvm;
  KD-1 42 T + 27 R cases, KD-2 79 R cases.
- Mutants: 18, all killed (14 by cases, 4 rejected by the verifier: `pending_off`, `no_last` invariant; `anchor_rev`,
  `time_present` ensures).
- Structure vs hand: 0 (same fns in the same order; per pick the same loops, set / map inserts, output pushes).
- rs/llvm: verifies and runs for both picks; the `position` map is a local `HashMap<String, i64>` read by `map_get`, so
  LG16-L1 (entry param / result, `map_contains`) is not hit. The `pick_compactions` rs/llvm cell stays off the gate as
  the brief says.

Perf, smoke, loaded (Mac 1-min load 11; 9 rounds, median ns; ratio Pruv / hand; allocs per round Pruv / hand):

| Cell | rs/rust ratio | rs/llvm ratio | rs/llvm allocs |
|---|---|---|---|
| `pick_delegations` M 1,000 | 0.942 | 1.619 | 208 / 122 |
| `pick_delegations` L 100,000 | 0.984 | 2.166 | 10,005 / 5,027 |
| `pick_compactions` M 1,000 | 0.965 | 1.799 | 600 / 320 |
| `pick_compactions` L 100,000 | 1.001 | 1.667 | 50,111 / 25,080 |

rs/rust: smoke only, counted in REMEAS-n (allocs equal to hand). rs/llvm >= 1.5x in every cell: the same source is at
hand speed on rs/rust, so hand and Pruv split only on rs/llvm, where the String sets / map are the native string table
(`pruv_str_map_*`), a chained table: `pruv_str_map_insert` takes the `own()` key without a copy but allocates a 48-byte
node per new entry (`pruv_raw_alloc_v3(6, 8, 8)`), where hand's std `HashSet` / `HashMap` store entries inline; so every
new key costs two allocations instead of one, plus the chain walk on lookups. Row LMAPDJ-M1 (rs/llvm set / list runtime allocs); the rs/llvm cells stay off the gate.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | comp n=1000 | 0.989 (0.939-1.034) | noise band (under median) |
| rs/rust | dele n=1000 | 0.976 (0.927-1.007) | noise band (under median) |
| rs/rust | comp n=100000 | 0.969 (0.950-1.006) | noise band (under median) |
| rs/rust | dele n=100000 | 0.971 (0.924-1.035) | noise band (under median) |
| rs/llvm | comp n=1000 | 0.647 (0.577-0.686) | at or under hand |
| rs/llvm | dele n=1000 | 0.568 (0.517-0.657) | at or under hand |
| rs/llvm | comp n=100000 | 0.835 (0.823-0.899) | at or under hand |
| rs/llvm | dele n=100000 | 1.009 (0.969-1.070) | noise band (over median) |
