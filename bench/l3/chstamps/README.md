# LMAP-DZ — change stamps (Lair `change-stamps.ts`)

Lair commit `b64726c5` (the file is unchanged at Lair HEAD `38275d93`).

| Piece | Lair file:line | Here |
|---|---|---|
| `EXPIRY_TIMER_MAX_DELAY_MS` | `src/shared/common-memory.ts:10` | `pub fn expiry_timer_max_delay_ms() -> i64` (2147483647) |
| `arm`: `next ? Date.parse(next) : NaN`, `Number.isFinite` | `src/backend/change-stamps.ts:36-37` | `pub fn next_at_ms(has_next: i64, next_at: str) -> i64` (`ms_from_iso` of `bench/l3/lib/isotime.pruv`; `i64::MIN` = no timer) |
| `arm`: `Math.min(MAX, Math.max(0, at - Date.now() + 50))` | `src/backend/change-stamps.ts:44` | `pub fn delay_for(at_ms, now) -> i64` |
| `arm`'s delay for one `next()` answer | `src/backend/change-stamps.ts:36-44` | `pub fn arm_delay(has_next: i64, next_at: str, now: i64) -> i64` (-1 = no timer) |
| timer callback: `Date.now() >= at` | `src/backend/change-stamps.ts:42` | `pub fn fire_due(at_ms, now) -> bool` |
| `fields()` spreads | `src/backend/change-stamps.ts:55` | `pub fn present_bits(common_memory, edges) -> i64` |
| `createChangeStamps` state, `memoryChanged`, `rulesChanged`, `fields`, `dispose`, the timer callback's branches | `src/backend/change-stamps.ts:20-59` | `pub fn fold_stamps(start: i64, ops: [i64], args: [i64]) -> Vec<i64>` |

Code fns: ops `op_memory` 1, `op_memory_edge` 2, `op_rules` 3, `op_fields` 4, `op_fire` 5, `op_dispose` 6; outputs
`out_arm` 1, `out_fields` 2, `out_notify` 3, `out_stop_disposed` 4, `out_stop_closed` 5.

Not ported (host): the timer object (`setTimeout` / `clearTimeout` / `unref`, `disarm`), the `ExpiryEdge` calls
(`closed()`, `next()` with its `try`, `notify()` with its `try`), `Date.now()` (the `start` default and every `now`), the
`ChangeStampFields` record.

Files: `hand/chstamps.rs` (hand Rust, written first; `iso_parse` / `digits` / `days_from_civil` copied unchanged from
`bench/l3/isotime/hand/isotime.rs`), `root.pruv` (the port, same structure; `mod isotime` from `../lib`; private
`no_at()` = hand's `i64::MIN`), `harness.rs` (cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py`
(runner), `pruv.json`.

## Entries

`fold_stamps` is the closure state as an op-stream fold. `ops[i]` is an op code; `args` holds three values per op
(`at`, `now`, `closed`), read by fire ops only: `at` is the instant the timer was armed for, `now` the clock at the
wake, `closed` the host's `edge.closed()` answer (1 = closing). The output is a flat list of records:

- `[1]` arm request (`arm()` past its `disposed` test): the host clears its timer, and with an edge asks `closed()`,
  then `next()`, and arms `arm_delay(...)` when it is not -1;
- `[2, bits, commonMemory, edges, rules]` per `fields()` (bits 1 = `commonMemoryStamp` present, 2 = `commonMemoryEdges`
  present);
- `[3]` notify (the boundary bumped both counts);
- `[4]` a wake after `dispose()` (stops before `closed()`), `[5]` a wake while closing (`closed()` was asked).

A fields op on a stale state clears `stale` and, unless disposed, emits the arm request before its record; a fire op
that is not due clears `stale` and emits an arm request (the TS re-arm). The fold is online: the output for a prefix of
`ops` is a prefix of the output for all of them, so the host may refold or keep state.

Contracts pin: `next_at_ms` none -> `i64::MIN`, else inside the ISO range with offsets; `delay_for` the three clamp
cases exactly (0 at or below 0, MAX at or above MAX, `at - now + 50` between); `arm_delay` no text -> -1, else
0..=MAX; `fire_due` = `now >= at`; `present_bits` its four cases; `fold_stamps` empty ops -> empty output, output at
most 6 per op, a leading fields op -> `[1, 2, 0, 0, 0, start]`. Domain: `0 <= start` and `start + len(ops) <= 2^53 - 1`
(rules stays an exact JS number), `now` within ±(2^53 - 1).

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `Date.parse(next)` accepts non-ISO texts (`Jan 1 2026`, RFC 2822, `2026-01-01 00:00:02Z`, `+002026-…`, one-digit fractions, no seconds, no zone, a leading space, `2026/01/01`, full-width digits) and arms a timer for them | only the ISO forms (`ms_from_iso`); spec judge `isoParse` = the isotime regex gate before `Date.parse` | intent (`next()` returns stored `toISOString` stamps) |

`spec.ts` is the Lair copy with KD-1; run.py counts the cases where `ts != spec` and compares both lanes against `spec`.
`2026-02-30` (rolls to March 2) and `24:00:00` are taken by both. Input domain: UTF-8 strings.

## How to run

```
python3 bench/l3/chstamps/run.py                    # cases, mutants, structure, perf (needs /Users/spica4345/Projects/lair at b64726c5)
python3 bench/l3/chstamps/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/chstamps/run.py --lair-copy DIR    # DIR/src/backend/change-stamps.ts as it is at b64726c5
```

On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/chstamps/run.py --only cases
--lair-copy <copy>'` (exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`; `--lib ../lib` for `isotime`. `run.py` asserts each TS block (LMAP-O form) occurs
exactly once in the source, writes `work/lair/stamps.ts` (+ the constant and a type alias) and `spec.ts`, runs
`judge.mjs` with `TZ=UTC` (fake `setTimeout` / `clearTimeout` / `Date.now` and an edge per case) and compares every case
line on rs/rust and rs/llvm. The harness plays the host: it refolds the op prefix after each op and answers arm
requests the way the TS edge calls go, logging in the judge's format.

## Results (2026-12-05)

- Cases (PC lane): 4,414 (1,396 `D` arm delays incl. every clamp edge per ISO form and the range ends, 3,018 `S` op
  streams incl. edge streams), 0 unexplained differences on rs/rust and rs/llvm; KD-1 22 D + 336 S cases.
- Mutants (PC lane): 17, all killed (10 by cases, 7 rejected by the verifier: `max_delay`, `delay_slack`, `delay_floor`,
  `empty_text`, `fire_gt`, `bits_edges` ensures; `rules_zero` invariant).
- Structure vs hand: 0 (same fns in the same order; the same loops, ifs and output pushes per fn).

Perf, smoke, loaded (Mac 1-min load 41; 15 rounds, lanes interleaved per round, median ns; ratio Pruv / hand):

| Cell | rs/rust ratio | rs/llvm ratio | allocs Pruv / hand |
|---|---|---|---|
| `fold_stamps` M 10,000 ops | 0.996 | 0.984 | 14 / 14 |
| `fold_stamps` L 1,000,000 ops | 0.961 | 0.688 | 21 / 21 |
| `arm_delay` L 100,000 ISO stamps | 0.698 | 1.028 | 0 / 0 |

Every cell under 1.5x: smoke only, counted in REMEAS-n. The `ms_from_iso` cost does not show (`arm_delay` at or under
hand), so LGTIME-P1 (`iso_from_ms`) is not hit.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | arm n=100000 | 0.884 (0.878-0.899) | at or under hand |
| rs/rust | fold n=10000 | 0.976 (0.960-1.005) | noise band (under median) |
| rs/rust | fold n=1000000 | 0.985 (0.977-0.998) | at or under hand |
| rs/llvm | arm n=100000 | 0.864 (0.856-0.873) | at or under hand |
| rs/llvm | fold n=10000 | 1.002 (0.984-1.029) | noise band (over median) |
| rs/llvm | fold n=1000000 | 0.982 (0.935-0.994) | at or under hand |
