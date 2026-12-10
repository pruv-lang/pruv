# LMAP-DZ / LMAP-ABO — change stamps (Lair `change-stamps.ts`)

Lair commit `dc75b4738`. Both judged files are unchanged from the first port's pin to this one; at Lair `c7ce6302b`
`change-stamps.ts` is still the same and the `common-memory.ts` constant has moved to line 13.

| Judged lines | What | sha256 of the lines |
|---|---|---|
| `src/shared/common-memory.ts:10` | `EXPIRY_TIMER_MAX_DELAY_MS` | `5abc4b1ce2d59d1760f3e64b60bdd903c2d6ec72751806aa475219185608519c` |
| `src/backend/change-stamps.ts:11-18` | `ExpiryEdge` | `20194cf665fc95e7b90cddcccfdd1dddc9e5e5b10f34dd84d0b3f6ff91888971` |
| `src/backend/change-stamps.ts:20-60` | `createChangeStamps` | `6a9ecd159708e4f5d568981243139d4579c7801a43c5bc988caa3e176d8caf97` |

| Piece | Lair file:line | Here |
|---|---|---|
| `EXPIRY_TIMER_MAX_DELAY_MS` | `src/shared/common-memory.ts:10` | `expiry_timer_max_delay_ms() -> i64` |
| `arm`: `next ? Date.parse(next) : NaN`, `Number.isFinite` | `src/backend/change-stamps.ts:36-37` | `next_at_ms(has_next: bool, next_at: str) -> Option<i64>` (`ms_from_iso` of `bench/l3/lib/isotime.pruv`) |
| `arm`: `Math.min(MAX, Math.max(0, at - Date.now() + 50))` | `src/backend/change-stamps.ts:44` | `delay_for(at_ms, now) -> i64` |
| `arm`'s delay for one `next()` answer | `src/backend/change-stamps.ts:36-44` | `arm_delay(has_next, next_at, now) -> Option<i64>` (`None` = no timer) |
| timer callback: `Date.now() >= at` | `src/backend/change-stamps.ts:42` | `fire_due(at_ms, now) -> bool` |
| `createChangeStamps` state, `memoryChanged`, `rulesChanged`, `fields`, `dispose`, the timer callback's branches | `src/backend/change-stamps.ts:20-59` | `fold_stamps(start: i64, ops: Vec<Op>) -> Vec<Event>` |

Not ported (host): the timer object (`setTimeout` / `clearTimeout` / `unref`, `disarm`), the `ExpiryEdge` calls
(`closed()`, `next()` with its `try`, `notify()` with its `try`), `Date.now()` (the `start` default and every `now`), the
`ChangeStampFields` record (the host leaves a key out when its count is 0).

Files: `hand/chstamps.rs` (hand Rust, written first; `iso_parse` / `digits` / `days_from_civil` copied unchanged from
`bench/l3/isotime/hand/isotime.rs`), `root.pruv` (the port, same types and fns; `mod isotime` from `../lib`),
`harness.rs` (cases + perf; the only place with case text / log words), `judge.mjs` (Node judge on the cut Lair lines),
`run.py` (runner), `pruv.json`.

## Entries

`fold_stamps` is the closure state as a fold over the calls made on it.

- `enum Op { Memory, MemoryEdge, Rules, Fields, Fire(at, now, closed), Dispose }`: `memoryChanged()`,
  `memoryChanged(true)`, `rulesChanged()`, `fields()`, the timer callback (the instant the timer was armed for, the
  clock at the wake, the host's `edge.closed()` answer), `dispose()`.
- `enum Event { Arm, Fields(common_memory, edges, rules), Notify, StopDisposed, StopClosed }`: an arm request (`arm()`
  past its `disposed` test: the host clears its timer, and with an edge asks `closed()`, then `next()`, and arms
  `arm_delay(...)` when it is `Some`), one `fields()` answer, `edge.notify()`, a wake after `dispose()` (stops before
  `closed()`), a wake while closing (`closed()` was asked).

A `Fields` op on a stale state clears `stale` and, unless disposed, emits `Arm` before its answer; a `Fire` op that is
not due clears `stale` and emits `Arm` (the TS re-arm). The fold is online: the output for a prefix of `ops` is a prefix
of the output for all of them, so the host may refold or keep state.

Contracts: `next_at_ms` is `None` without a non-empty text, else inside the ISO range with offsets; `delay_for` the three
clamp cases exactly (0 at or below 0, MAX at or above MAX, `at - now + 50` between); `arm_delay` no text -> `None`, else
0..=MAX; `fire_due` = `now >= at`; `fold_stamps` empty ops -> empty output, at most 2 events per op, a leading `Fields`
op -> `[Arm, Fields(0, 0, start)]` first. Domain: `0 <= start` and `start + len(ops) <= 2^53 - 1` (rules stays an exact
JS number), `now` within ±(2^53 - 1). `Option<str>` is not available, so `next()`'s answer stays `has_next` + `str`
(LMAPAAE-G1).

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `Date.parse(next)` accepts non-ISO texts (`Jan 1 2026`, RFC 2822, `2026-01-01 00:00:02Z`, `+002026-…`, one-digit fractions, no seconds, no zone, a leading space, `2026/01/01`, full-width digits) and arms a timer for them | only the ISO forms (`ms_from_iso`); spec judge `isoParse` = the isotime regex gate before `Date.parse` | intent (`next()` returns stored `toISOString` stamps) |

`spec.ts` is the Lair copy with KD-1; run.py counts the cases where `ts != spec` and compares both lanes against `spec`.
`2026-02-30` (rolls to March 2) and `24:00:00` are taken by both. Input domain: UTF-8 strings.

## How to run

```
python3 bench/l3/chstamps/run.py                    # cases, mutants, structure, perf
python3 bench/l3/chstamps/run.py --only structure   # or cases / mutants / perf
python3 bench/l3/chstamps/run.py --lair-copy DIR    # DIR holds the two files above as they are at dc75b4738
```

The Lair repo is `LAIR_REPO` (default `~/Projects/lair`). On the PC Linux lane use `work/gate/linuxrun.sh` with
`--lair-copy` (exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`; `--lib ../lib` for `isotime`. `run.py` cuts the ranges by line number, asserts their
sha256, writes `work/lair/stamps.ts` and `spec.ts`, runs `judge.mjs` with `TZ=UTC` (fake `setTimeout` / `clearTimeout`
/ `Date.now` and an edge per case) and compares every case line on rs/rust and rs/llvm. The harness plays the host: it
refolds the op prefix after each op and answers arm requests the way the TS edge calls go, logging in the judge's format.

## Results (2026-12-11, Rust shape)

- Cases (Mac and PC Linux): 4,454 (4,414 generated as before + 40 fixed), 0 unexplained differences on rs/rust and
  rs/llvm; KD-1 23 D + 336 S cases.
- Mutants (Mac): 17, all killed (11 by cases; 6 rejected by the verifier: `max_delay`, `delay_slack`, `delay_floor`,
  `empty_text`, `fire_gt` ensures; `rules_zero` invariant).
- Structure vs hand: 0 (6 fns, 2 types; the same loops, ifs, matches, arms, equality tests and pushes per fn).

Perf, smoke only (PC Linux, main 95b190b3 + this port, 9 rounds, lanes interleaved, ratio Pruv / hand):

| Cell | rs/rust time | rs/rust memory | rs/llvm time | rs/llvm memory (allocs, peak heap B, max RSS) |
|---|---|---|---|---|
| `fold_stamps` M 10,000 ops | 0.738 | same | 1.305 | 13 / 12, 713216 / 393216, 1.000 |
| `fold_stamps` L 1,000,000 ops | 0.991 | same (RSS 0.998) | 1.607 | 20 / 19, 82331648 / 50331648, 1.383 |
| `fold_stamps` tiny (one `Fields`) | 0.990 | same | 1.948 | 2 / 1 per call, 160 / 128, 1.000 |
| `arm_delay` L 100,000 ISO stamps | 0.569 | same | 0.838 | same |

rs/llvm over hand in the three fold cells: the generated binding copies the `Vec<Op>` param element by element into a
new Vec (32 B each) on every call and converts the `Vec<Event>` result in a second pass (GAPS LMAPABO-P1..P3, read from
the binding, not isolated by a variant run).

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
