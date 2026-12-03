# bench/l3/turns — LMAP-M: turns and sends

Lair source: `/Users/spica4345/Projects/lair` at commit `657ef63e1320da98ee1498670afb17dae220bfff` (read only).

| Lair piece | hand (`hand/turns.rs`) / Pruv (`root.pruv`) |
|---|---|
| `src/shared/turn-outcome.ts` `activityOutcome` | `activity_outcome(kind, status, exit_code: Option<i64>, search_exempt) -> Outcome` |
| `src/logic/send-cancel.ts` `sameSendCancelTarget` | `same_send_cancel_target(a_present, a_turn, a_has_steer, a_steer, b_…)` + `same_steer` |
| `src/logic/delegation-time.ts` `delegationLongSeconds` | `delegation_long_seconds(mode, has_timeout, timeout_minutes: i64)` |
| `src/cli/lair.ts` `limitFor` (private) | `limit_for(wait)` |
| `src/logic/board-spot.ts` `freeBoardSpot` | `free_board_spot(cards: Vec<Card>, w, h, limit) -> Spot` + `hits` (the `.some`, as a loop) |

## Boundary decoding

- `kind`, `status`, `mode`, `turnId`, `steerId` are compared byte for byte (cases include near-miss words: case, trailing
  space, one letter short or long, Korean). `searchExempt` is `=== true` (missing = false). `exitCode` is `Option<i64>`.
- `steerId` missing is the empty string: `same_steer(a_has, a, b_has, b)`; a missing target (`undefined`) is `*_present = false`.
- `timeoutMinutes` is a whole minute count, missing = 60. Lair stores only integers 1..180 (`store.ts` checks
  `Number.isInteger`), so `Math.round(t * 30)` is `t * 30`; LG-20 is not hit and no row is written.
- Cards and sizes are integer px (`boards.ts` rounds `h`, the renderer passes `clientWidth - 24`).
- TS `'ok'` is `Outcome::Done` (`Ok` is a Pruv keyword).

## Intent / bug / accident

| behaviour | kind | handling |
|---|---|---|
| fixed priority declined → search no-result → failed / non-zero exit → running → ok | intent | pinned by `ensures` |
| no-result needs `kind === 'command'` and `searchExempt === true` (old records without the mark stay failed) | intent | pinned |
| a negative exit code is failed (`!== 0`) | intent | pinned (mutant `exit_any_nonzero`) |
| missing `steerId` equals `''` (so `{steerId: ''}` matches a body target) | intent (brief: pin it) | pinned |
| command delegation: max(30 min, half the limit); negative/zero limit falls back to 30 min | intent | pinned |
| `freeBoardSpot` never fills a gap above the lowest card; on a bottom tie the first card wins (strict `>`) | accident kept | same in hand and Pruv; judged by cases (`tie_last` mutant) |
| zero / negative card sizes never overlap; a new card wider than the board still tries `x = 16` once | accident kept | same, judged by cases |

No bugs found; no known differences (the judge's spec column equals the TS column).

## Structure vs hand (diff = 0)

Read from the generated Rust (`pruvc root.pruv -o x.rs`): same functions, same `while` loops (`same`, `hits`, both
`free_board_spot` scans), the card copied by value (`let c = cards[i]`), no allocation in either (0 allocs per round
in the perf cell), `if let Some(code)` for the exit code, `let mut right` / `let mut y` for the two `Math.max`.

## How to run

```
python3 bench/l3/turns/run.py --only cases     # Node judge over Lair at 657ef63e, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/turns/run.py --only mutants   # 15 string edits of root.pruv
python3 bench/l3/turns/run.py --only perf      # M/L cells vs hand (--sizes 10000,100000)
# lanes without the Lair repo: --lair-copy DIR (DIR/src/... holding run.py's LAIR_FILES at 657ef63e)
# rs/llvm needs --llvm-trust-callers until LMAPM-G1 (below) is closed
```

The judge (`judge.mjs`, Node 26 strips the types) runs the Lair modules as written; `run.py`'s copy stubs the i18n import
of turn-outcome.ts (only `finishedState` uses it), inlines delegation-time.ts's three constants from `shared/contracts.ts`,
lifts the one `limitFor` line of `cli/lair.ts` over the real `shared/cli-door.ts`, and adds `.ts` to relative imports.

## Results (PC Linux lane, seed 1, 3000 random per piece)

- rs/rust: 11033 cases (A 4440, S 3169, D 405, L 2, B 3017), 0 unexplained differences, 0 known differences.
- rs/llvm: **does not compile** — LMAPM-G1: a runtime entry `requires` reading a `Vec<record>` element field
  (`forall i in 0..len(cards): cards[i].x <= …`) is `codegen/unsupported_type` ("this expression as an aggregate operand
  … in a runtime requires"). Minimal repro: `pub struct P { x: i64 } pub fn f(v: Vec<P>) -> i64 requires forall i in
  0..len(v): v[i].x <= 10 { return len(v); }` fails on llvm, ok on rust. With `--trust-callers` (no runtime entry
  check, labelled probe): 11033 cases, 0 unexplained differences.
- Mutants 15/15 killed: 13 rejected by the verifier (ensures / invariant), `tie_last` by 1 case, `top_from_gap` by 2119 cases.
  (`default_15` was replaced by `default_61`: any default <= 60 gives the same 1800.)
- Perf (median of 9; Linux lane, not a quiet perf lane — carried for a quiet-lane rerun), ratio Pruv / hand, 0 allocs:

| cell | rs/rust M (1e4) | rs/rust L (1e5) | rs/llvm* M | rs/llvm* L |
|---|---|---|---|---|
| outcome (n calls) | 0.991 | 0.990 | 1.160 | 1.091 |
| board (one call, n cards) | 1.070 | 0.990 | 0.742 | 0.867 |

\* `--trust-callers`. rs/llvm `outcome` is a tiny fn called across objects: LG-4 (measured, not worked around). rs/rust
`board` includes the O(n) runtime entry `requires` over the cards (LMAPI-N2).
