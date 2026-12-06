# recoverypick

Pruv port of the recovery view from Lair commit `8bd72631`, `src/renderer/recovery-view.ts`.

| Source lines | Entry |
| --- | --- |
| 33–41 | `state_code` |
| 42–44 | `unusable` |
| 46–50 | `default_is_metered` |
| 52–65 | `other_accounts` |
| 66–70 | `key_codes` |
| 76 | `times_max` |
| 78–96 | `timer_delay` |
| 97–117 | `repaint_update` |
| 181–188 | `turn_reset_source` |
| 189–199 | `recovery_key` |
| 200–250 | `card_plan`, `account_verdict`, `any_running` |
| 252–264 | `bubble_kind` |

Codes are listed in numeric order unless shown explicitly.

| Value | Codes |
| --- | --- |
| Engine state | checking, ready, missing, unsupported-version, login-required, usage-limit, unknown |
| Turn status | running, waiting-approval, stopping, completed, failed, interrupted, unknown |
| Recovery kind | resume, limit-wait, fallback, overload, account |
| State label | usage-limit, uses-credits, ready, login-required, other |
| Login kind | other/absent, api-key, bedrock |
| Current account mode | undefined, null, string |
| Choice index | 0 default, added account index + 1 |
| Account verdict | no subscription choice, all unusable, usable choice |
| Account key | state × 8 + metered × 4 + credit × 2 + blocks |
| Timer | −1 no arm, otherwise delay in ms capped at 2147483647 |
| Reset source | −2 absent, −1 default, otherwise first matching added account index |
| Recovery key | −1 null, or mask 1 reset, 2 pending, 4 engine |
| Card line | none, resume, limit-wait, handoff, recoveryEnd |
| Bubble | −1 null, 0 autoContinue, 1–5 recovery kind + 1 |

## Known differences

The host retains labels, IDs, reset strings, and UI actions. The oracle projects
the TypeScript objects to codes and normalizes the repaint set to ascending order.
The runner permits zero unexplained differences.

## Contract gaps

The requested contracts verify. For `key_codes`, quantifying over wrapping
arithmetic on arbitrary i64 states gave `verify/verify_unknown`. The retained
contract specifies the exact encoding at every index in the judged state
range 0–6 and proves the output length for all inputs.

Pruv uses explicit i64 casts for vector indexes and `replace` for element
writes. The Rust host binding for a borrowed `Vec<String>` takes `&Vec<String>`
on rs/rust and `&[String]` on rs/llvm. Hand Rust takes a slice.
Both insertion helpers take `now` for Pruv's proof that each retained time
is in the future. The verdict scan guards choice indexes before reading
the parallel arrays.

For `other_accounts` in string mode (2), the contract pins the default entry,
order and index range, but not which ids are filtered out: a result holding only
the default entry would satisfy it. The Node judge covers the filter (the
`filter_ignores_current` mutant is caught by cases, not by the verifier).

## Run

From this directory, run `python3 run.py` with Node, Rust and an existing
`pruvc`. Use `--only cases|mutants|perf`, `--lair-copy DIR`,
`--seed 1 --random 1000`, `--rounds 5`, or `--hand-only`.
By default the excerpt comes from the pinned commit in the local Lair repo.
`--lair-copy` reads the same source path from the supplied directory.
The judge asserts the excerpt line by line and resets timers and app state
between cases. Outputs go in `work/`.

The performance smoke alternates hand and Pruv per round and skips macOS.
Expect the rs/llvm `card_plan tiny` ratio to reflect the cross-object call
overhead seen in LMAPJE-P1 and LMAPKR-P1.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 41.0-49.2 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | other_accounts M | 0.978 (0.935-1.108) | noise band (under median) |
| rs/rust | repaint_update M | 0.573 (0.441-0.604) | at or under hand |
| rs/rust | repaint_update L | 0.563 (0.522-0.601) | at or under hand |
| rs/rust | card_plan tiny | 0.999 (0.921-1.087) | noise band (under median) |
| rs/llvm | other_accounts M | 1.208 (1.117-1.249) | over hand in every run |
| rs/llvm | repaint_update M | 0.501 (0.464-0.644) | at or under hand |
| rs/llvm | repaint_update L | 0.510 (0.458-0.551) | at or under hand |
| rs/llvm | card_plan tiny | 1.268 (1.244-1.584) | over hand in every run |
