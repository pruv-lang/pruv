# LMAP-FD — delegation / session usage totals (Lair `delegation/usage.ts`)

Lair commit `67a8cfa4` (`usage.ts` there is identical to the working tree at `836be5d6`). The decision half only; the
host reads the records, resolves the attempt account and assembles the result objects.

| Piece | Lair file:line | Here |
|---|---|---|
| `usageExecutions` (+ `ran`) | `src/backend/delegation/usage.ts:18` | `pub fn executions_of(...) -> Vec<i64>` (0/1 flag per write attempt, one flag for the item, none for command) + `fn ran` |
| `addUsage` | `src/backend/delegation/usage.ts:29` | `pub fn usage_sum(...) -> [i64]` (7 per slot) + `pub fn cost_sum(...) -> [i64]` (4 per slot) |
| `delegationUsageTotal` | `src/backend/delegation/usage.ts:44` | `pub fn has_total(mode)` + `executions_of` + the sums on one slot |
| `usageRowOf` | `src/backend/delegation/usage.ts:59` | `pub fn row_of(...) -> bool` (the row values are the sums' columns) |
| `addUsageRow` | `src/backend/delegation/usage.ts:78` | the add path of `usage_sum` / `cost_sum`; `canceledUsage` start rows are the reset path |
| `usageOf` | `src/backend/delegation/usage.ts:94` | `pub fn group_slots(present, codes, texts) -> Vec<i64>` (engine / role / account maps), `pub fn summaries_of`, `pub fn compactions_of` |
| `copiedTurn` | `src/logic/records.ts:4` | `pub fn copied_turn` copied unchanged from `bench/l3/threadslot` |
| `RUNNING.has` | `src/backend/requests/common.ts:13` | `pub fn is_running` + `fn turn_running` / `turn_waiting_approval` / `turn_stopping` copied unchanged from `bench/l3/sesswait` |
| `attemptLive` | `src/backend/delegation-write.ts:906` | `pub fn attempt_live` copied unchanged from `bench/l3/delrestore` |

Not ported (host): `attemptAccount` (`delegation-write.ts:908`; the host passes the resolved account text per
execution), the session / delegation reads, the flattening of `priorUsage` lists before each flag, the result object
assembly (`{...}` spreads, `undefined` for an empty map) and the order of `Map` values (the host walks the slots, which
`group_slots` numbers in first-seen order).

Files: `hand/delusage.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (host glue,
cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

- status: delrestore codes (running 0, completed 1, failed 2, timeout 3, stopped 4, interrupted 5, unknown 6,
  preparing 7). mode: other 0, write 1, command 2. turn status: sesswait codes (running 0, waiting-approval 1,
  stopping 2, completed 3, failed 4, interrupted 5, unknown 6). engine: claude 0, codex 1, grok 2, agy 3, kiro 4.
  role: research 0, implement 1, review 2, none 3.
- `usage_sum` per slot: `[count, known, input, cached, output, cw present, cw sum]`; `cost_sum` per slot:
  `[cost present, micro-dollars, costKnown present, costKnown]`. Slot -1 skips a row; a reset row replaces its slot
  (`rows.set(engine, { ...saved })`, keeping the first-seen position as `Map.set` does).
- `group_slots`: slot per row in first-seen order of the (code, text) pair, -1 for a row not present (no engine).
  The account key `engine\naccount.id` is the pair (engine code, id text, `""` when absent).
- Optional fields are host flags; an absent usage passes 0 tokens and `cachedInputTokens ?? 0` passes 0.
- Costs are i64 micro-dollars; the host converts each cost once with `Math.round(cost * 1e6)`.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `Math.round((sum + cost) * 1e6) / 1e6` rounds the f64 sum after every add, so a cost with more than six decimals can land on the other side of a .5 micro | each cost rounded to micros once, summed exactly. Spec judge: `(Math.round(sum * 1e6) + Math.round(cost * 1e6)) / 1e6` at the four sites | accident (f64 noise in a shown cost) |

Every case where `lair.ts` and `spec.ts` differ is a KD case; the port is compared with the spec there.

## Results

- Cases (seed 1, 20,000 random each of T / R / U + 1,000 large sessions + boundaries): 61,051 cases, 0 unexplained
  differences on rs/rust and rs/llvm (PC Linux lane); KD-1 judged by spec in 3.
- Mutants: 13/13 killed (7 by the verifier, 6 by cases).
- Structure: 11 pub fns, same names in the same order as the hand.
- Perf (smoke, loaded; Mac load ~10-15): every cell under 1.5x hand; smoke only, owed to REMEAS-2.

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/delusage/run.py                 # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 67a8cfa4)
PRUVC_RS=<pruvc> python3 bench/l3/delusage/run.py --only cases    # or mutants / perf
python3 bench/l3/delusage/run.py --only cases --lair-copy DIR     # DIR holds the four src/ files at 67a8cfa4
```

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.9-3.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | usage_sum n=100000 | 0.999 (0.987-1.038) | noise band (under median) |
| rs/rust | cost_sum n=100000 | 1.028 (1.027-1.080) | over hand in every run |
| rs/rust | group_slots n=1000x200 | 1.000 (0.970-1.026) | noise band (under median) |
| rs/llvm | usage_sum n=100000 | 0.990 (0.978-1.023) | noise band (under median) |
| rs/llvm | cost_sum n=100000 | 1.030 (1.010-1.032) | over hand in every run |
| rs/llvm | group_slots n=1000x200 | 0.997 (0.991-1.016) | noise band (under median) |
