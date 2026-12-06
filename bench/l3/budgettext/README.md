# bench/l3/budgettext — LMAP-CR: budget refusal and continue text

Lair source: `/Users/spica4345/Projects/lair` at commit **17101ad5** (read with `git show 17101ad5:<path>`):

- `src/backend/request-budget.ts`: `COUNTER_NAME`, `BUDGET_TEXT` (`refusal`, `continueText`, `cardMissing`; the
  `card` error table is not ported), `NO_LIMIT_TEXT`, `limitText`, `amountText`, `refusalWire`, `refusal`,
  `continueText`, `cardMissing`, `budgetUnitOf`.
- `src/shared/request-budget.ts:26` `DEFAULT_BUDGET` (as fns), `:23` `BUDGET_COUNT_KEYS` (order of `used` / `limits`).
- `src/shared/schedule-lists.ts:39` `BUDGET_COUNTERS` (reason codes), `src/shared/engine-text.ts` `engineText`.

Not ported: `validText`, `validLines`, `RequestBudgets` (bench/l3/budget owns the budget logic; this folder never
touches it). Hand Rust first (`hand/budgettext.rs`), then the Pruv port (`root.pruv`) with the same structure.

## Parameters

| TS | port |
|---|---|
| `reason: BudgetCounter` | `reason: i64`, 0 time, 1 delegations, 2 commands, 3 reviews, 4 checks (`requires 0..4`) |
| `language` (`ko`/`en`, others fall back to `ko`) | `lang: i64`, 1 en, anything else ko (the host maps ja/zh/… to 0) |
| `budget.used.activeMs` | `used_ms: i64`, `requires 0 <= used_ms <= 2^53-1`; minutes = i64 `used_ms / 60000` |
| `budget.used[counter]` | `used: [i64]`, 4 counts in `BUDGET_COUNT_KEYS` order (delegations, commands, reviews, checks) |
| `budget.limits` | `limits: [i64]`, `timeMinutes` then the 4 counts (index = reason code) |
| `budget.unlimited` | `unlimited: bool` |
| `setting: BudgetLimits \| undefined` | `has: bool`, `limits: [i64]` |

Counts and limits are `requires |x| <= 2^53-1` (what a JS number prints as an integer). `floor(x / 60000)` and i64
division agree for every `0 <= x <= 2^53` (checked in Node), so the minutes are not a known difference.

## Pieces and entries

| Lair | Pruv entry | rs/rust | rs/llvm |
|---|---|---|---|
| `refusal` | `budget_refusal` | gate | gate |
| `continueText` | `budget_continue_text` | gate | gate |
| `cardMissing` | `budget_card_missing` | gate | gate |
| `limitText` | `limit_text` | gate | gate |
| `budgetUnitOf` | `budget_unit_of -> BudgetUnit` | gate | gate |
| `refusalWire` | `refusal_wire -> WireText { key: String, used, limit }` (R-6f-16) | gate | gate (LG-OWNOUT) |

## Structure (hand Rust → Pruv)

| hand/budgettext.rs = root.pruv (same order) | TS |
|---|---|
| `default_time_minutes` … `default_checks` | `DEFAULT_BUDGET` |
| `counter_name(reason, lang)`, `counter_key(reason)` | `COUNTER_NAME` + `engineText`, the `BudgetCounter` id |
| `no_limit`, `refusal_pre/_post`, `continue_pre/_post` | `NO_LIMIT_TEXT`, the two template halves around `${counter} ${amount}` |
| `push_limit`, `limit_text` | `limitText` (builder form + pub entry) |
| `push_amount` | `amountText` |
| `budget_text` | the shared `pre + name + ' ' + amount + post` of `refusal` / `continueText` |
| `budget_refusal`, `budget_continue_text`, `budget_card_missing` | `refusal`, `continueText`, `cardMissing` |
| `BudgetUnit`, `budget_unit_of` | `BudgetUnit`, `budgetUnitOf` |
| `WireText`, `refusal_wire` (after the WIRE line) | `WireText`, `refusalWire` |

23 fn / struct names, structure diff 0 (`run.py` compares them). Contracts pin the text lengths per language
(e.g. `refusal_pre` en 26 / ko 14 bytes, `budget_refusal` en 209..248, `card_missing` en 217 / ko 228), the exact
`counter_key` per reason, the push growth of `push_limit` / `push_amount`, the `budget_unit_of` fields and the wire
`used` / `limit` against the inputs; none holds for an empty result.

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| ja / zh (any other language) fall back to the ko text | intent | same (`lang != 1` → ko) |
| `unlimited` prints `no limit` / `제한 없음` in place of every limit, time included | intent | same |
| time is shown in whole minutes, floored | intent | i64 division, `used_ms >= 0` |
| `refusalWire` ignores `unlimited` and sends the raw limit | accident | kept |
| `budgetUnitOf(setting)` leaves `defaultUnlimited` absent | accident | `false` |
| `engineText` throws when an entry has no value | unreachable for ko/en | not ported |

Known differences: none (no KD rows, no spec judge).

## Run

```
python3 bench/l3/budgettext/run.py                 # cases + mutants + perf smoke
python3 bench/l3/budgettext/run.py --only cases    # structure diff + Node judge vs hand vs Pruv, rs/rust and rs/llvm
python3 bench/l3/budgettext/run.py --only mutants  # 15 mutants of root.pruv (rs/rust)
python3 bench/l3/budgettext/run.py --only perf     # refusal / continue, M 1,000 and L 100,000 calls
python3 bench/l3/budgettext/run.py --lair-copy DIR # DIR holds the Lair files at 17101ad5 (no Lair repo needed)
```

`PRUVC_RS` points at the pruvc binary. `judge.mjs` imports the Lair lines that `run.py` asserts exactly (written to
`work/lair/budget.ts`, Node strips the types) and prints each case in the harness format.

## Results (2026-12-05, PC Linux lane)

- Cases: 7,460 (all reasons × 4 lang codes × unlimited × 8 limit vectors × 13 ms values, 3,000 random, L/C/B) —
  The historical run reported 0 differences on both back ends. With LG-OWNOUT, the full `refusalWire` record is on
  the gate on both back ends.
- Mutants: 15/15 killed (9 by cases, 6 rejected by the verifier: `ensures`).
- Perf, smoke, loaded (Pruv / hand, median of 9): rs/rust 0.95 / 0.95 (M), 1.00 / 1.02 (L);
  rs/llvm 0.87 / 0.89 (M), 0.89 / 1.08 (L) for continue / refusal. Smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-9 below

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

## Perf (PC Linux, REMEAS-9, K=5)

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
