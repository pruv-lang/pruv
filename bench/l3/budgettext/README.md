# bench/l3/budgettext — LMAP-CR / LMAP-ACS: budget refusal and continue text

Lair source: commit **dc75b4738** (`LAIR_REPO` env, default `~/Projects/lair`; read with `git show dc75b4738:<path>`,
or `--lair-copy DIR`). `run.py` cuts the judged lines by number and asserts their sha256 (no Lair text is stored here):

- `src/backend/request-budget.ts:68-110, 113-143, 157-160`: `COUNTER_NAME`, `BUDGET_TEXT` (`refusal`, `continueText`,
  `cardMissing`; the `card` error table is not ported), `NO_LIMIT_TEXT`, `limitText`, `amountText`, `refusalWire`,
  `refusal`, `continueText`, `cardMissing`, `budgetUnitOf`.
- `src/shared/request-budget.ts:26` `DEFAULT_BUDGET`, `:23` `BUDGET_COUNT_KEYS`.
- `src/shared/schedule-lists.ts:37` `BUDGET_COUNTERS`, `src/shared/engine-text.ts:54-58` `engineText`.

Not ported: `validText`, `validLines`, `RequestBudgets` (bench/l3/budget owns the budget logic; this folder never
touches it). Hand Rust first (`hand/budgettext.rs`), then the Pruv port (`root.pruv`) with the same structure.

## Parameters

| TS | hand Rust and Pruv |
|---|---|
| `reason: BudgetCounter` | `enum BudgetCounter { Time, Delegations, Commands, Reviews, Checks }` |
| `language: InstructionLanguage` | `enum Lang { Ko, En }` |
| `budget: RequestBudget` | `RequestBudget { used: BudgetUsage, limits: BudgetLimits, unlimited: bool }` |
| `budget.used` | `BudgetUsage { active_ms, delegations, commands, reviews, checks }`, all `usize` (`tools` / `failures` / `retries` are not read) |
| `budget.limits` | `BudgetLimits { time_minutes, delegations, commands, reviews, checks }`, all `usize` |
| `setting: BudgetLimits \| undefined` | `Option<BudgetLimits>` |
| `BudgetUnit extends BudgetLimits { defaultUnlimited? }` | `BudgetUnit { limits: BudgetLimits, default_unlimited: bool }` (`false` = absent) |

Entry `requires` keep every count, time and limit `<= 2^53-1` (what a JS number prints as an integer).
`floor(x / 60000)` and integer division agree for every `0 <= x <= 2^53` (checked in Node).

Outside the typed domain (not generated): `ja` / `zh` (not `InstructionLanguage`; Lair `engineText` falls back to the
ko text) and negative counts, times or limits (counters and checked limits are non-negative in Lair).

## Pieces and entries

| Lair | Pruv entry | rs/rust | rs/llvm |
|---|---|---|---|
| `refusal` | `budget_refusal` | gate | gate |
| `continueText` | `budget_continue_text` | gate | gate |
| `cardMissing` | `budget_card_missing` | gate | gate |
| `limitText` | `limit_text` | gate | gate |
| `budgetUnitOf` | `budget_unit_of` | gate | gate |
| `refusalWire` | `refusal_wire_args` + `refusal_wire_key` | gate | gate |

## Structure (hand Rust → Pruv)

| hand/budgettext.rs = root.pruv (same order) | TS |
|---|---|
| `default_budget` | `DEFAULT_BUDGET` |
| `counter_name(c, lang)`, `counter_key(c)` | `COUNTER_NAME` + `engineText`, the `BudgetCounter` id |
| `no_limit`, `refusal_pre/_post`, `continue_pre/_post` | `NO_LIMIT_TEXT`, the two template halves around `${counter} ${amount}` |
| `used_of`, `limit_of` | `budget.used[..]` / `budget.limits[..]` picked by counter (time in minutes) |
| `push_limit`, `limit_text` | `limitText` (builder form + pub entry; takes the `unlimited` bool, not the whole budget) |
| `push_amount` | `amountText` |
| `budget_text` | the shared `pre + name + ' ' + amount + post` of `refusal` / `continueText` |
| `budget_refusal`, `budget_continue_text`, `budget_card_missing` | `refusal`, `continueText`, `cardMissing` |
| `BudgetUnit`, `budget_unit_of` | `BudgetUnit`, `budgetUnitOf` |
| `WireText`, `refusal_wire` | `WireText`, `refusalWire` |

One language-forced difference: rs/llvm refuses a record holding an owned `String` as the result of a fn with `usize`
params (`codegen/small_int_unsupported`, GAPS LMAPUS-L1 / LMAPPLAN107-G1), so Pruv has `WireArgs { used, limit }` +
`refusal_wire_args` and `refusal_wire_key -> String` where the hand has `WireText` + `refusal_wire`; the harness joins
them. `run.py` compares fns and types: diff 0 apart from this split.

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| ja / zh fall back to the ko text | intent | outside the typed domain (`InstructionLanguage`) |
| `unlimited` prints `no limit` / `제한 없음` in place of every limit, time included | intent | same |
| time is shown in whole minutes, floored | intent | `usize` division |
| `refusalWire` ignores `unlimited` and sends the raw limit | accident | kept |
| `budgetUnitOf(setting)` leaves `defaultUnlimited` absent | accident | `false` |
| `engineText` throws when an entry has no value | unreachable for ko/en | not ported |

Known differences: none (no KD rows, no spec judge).

## Run

```
python3 bench/l3/budgettext/run.py                  # structure + cases + mutants + perf smoke
python3 bench/l3/budgettext/run.py --only structure # fns and types of root.pruv against the hand
python3 bench/l3/budgettext/run.py --only cases     # structure + Node judge vs hand vs Pruv, rs/rust and rs/llvm
python3 bench/l3/budgettext/run.py --only mutants   # 18 mutants of root.pruv (rs/rust)
python3 bench/l3/budgettext/run.py --only perf      # refusal / continue, M 1,000 and L 100,000 calls
python3 bench/l3/budgettext/run.py --lair-copy DIR  # DIR holds the Lair files at the pin (no Lair repo needed)
```

`PRUVC_RS` points at the pruvc binary. `judge.mjs` imports the cut lines (`work/lair/budget.ts`, Node strips the
types) and prints each case in the harness format.

## Results (LMAP-ACS, 2026-12-11)

- Cases: 1,864 (1,683 generated + 181 fixed; of the 7,460 generated inputs 3,675 are `ja` / `zh` and 2,102 hold a
  negative number, both outside the typed domain) — 0 differences on both back ends.
- Mutants: 18/18 killed (7 by cases, 11 rejected by the verifier: `ensures`).

## Results of the old shape (2026-12-05, i64 codes and flat slices)

- Cases: 7,460 (all reasons × 4 lang codes × unlimited × 8 limit vectors × 13 ms values, 3,000 random, L/C/B) —
  The historical run reported 0 differences on both back ends. With LG-OWNOUT, the full `refusalWire` record is on
  the gate on both back ends.
- Mutants: 15/15 killed (9 by cases, 6 rejected by the verifier: `ensures`).
- Perf, smoke, loaded (Pruv / hand, median of 9): rs/rust 0.95 / 0.95 (M), 1.00 / 1.02 (L);
  rs/llvm 0.87 / 0.89 (M), 0.89 / 1.08 (L) for continue / refusal. Smoke only, counted in REMEAS-n.

## Perf smoke of this shape (Mac mini, main 0f9bd08f, 2026-12-11)

`run.py --only perf`, median of 9 alternating rounds. Smoke only, not a counted measurement.

| back end | cell | n | time (Pruv/hand) | allocs | peak heap B | max RSS KB |
|---|---|---|---|---|---|---|
| rs/rust | continue | 1000 | 0.840 | 1000/1000 | 247/247 | 1888/1888 |
| rs/rust | refusal | 1000 | 0.880 | 1000/1000 | 261/261 | 1888/1888 |
| rs/rust | continue | 100000 | 0.821 | 100000/100000 | 247/247 | 26672/26672 |
| rs/rust | refusal | 100000 | 0.828 | 100000/100000 | 261/261 | 26672/26656 |
| rs/llvm | continue | 1000 | 0.878 | 1000/1000 | 247/247 | 1936/1936 |
| rs/llvm | refusal | 1000 | 0.911 | 1000/1000 | 261/261 | 1936/1936 |
| rs/llvm | continue | 100000 | 0.881 | 100000/100000 | 247/247 | 26720/26720 |
| rs/llvm | refusal | 100000 | 0.918 | 100000/100000 | 261/261 | 26720/26720 |

Every time cell is under hand (0.82-0.92x); allocations and peak heap are equal. One RSS cell is one page over (GAPS LMAPACS-P1).

## Perf of the old shape (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-9 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 42.7-43.3 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | continue n=1000 | 0.786 (0.703-0.848) | at or under hand |
| rs/rust | refusal n=1000 | 0.744 (0.648-0.754) | at or under hand |
| rs/rust | continue n=100000 | 0.866 (0.617-0.940) | at or under hand |
| rs/rust | refusal n=100000 | 0.698 (0.556-1.168) | noise band (under median) |
| rs/llvm | continue n=1000 | 0.680 (0.577-0.772) | at or under hand |
| rs/llvm | refusal n=1000 | 0.661 (0.525-0.721) | at or under hand |
| rs/llvm | continue n=100000 | 0.654 (0.456-0.880) | at or under hand |
| rs/llvm | refusal n=100000 | 0.622 (0.495-0.662) | at or under hand |

## Perf of the old shape (PC Linux, REMEAS-9, K=5)

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 3.7-4.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | continue n=1000 | 0.871 (0.822-0.903) | at or under hand |
| rs/rust | refusal n=1000 | 0.857 (0.801-0.889) | at or under hand |
| rs/rust | continue n=100000 | 0.879 (0.863-0.890) | at or under hand |
| rs/rust | refusal n=100000 | 0.863 (0.857-0.880) | at or under hand |
| rs/llvm | continue n=1000 | 0.732 (0.696-0.756) | at or under hand |
| rs/llvm | refusal n=1000 | 0.674 (0.651-0.693) | at or under hand |
| rs/llvm | continue n=100000 | 0.710 (0.708-0.728) | at or under hand |
| rs/llvm | refusal n=100000 | 0.721 (0.654-0.728) | at or under hand |
