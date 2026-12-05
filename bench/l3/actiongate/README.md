# LMAP-DH: app action always-ask / close / effect verdict (Lair @ 125f84be)

The verdict half of Lair's `src/backend/app-action-descriptions.ts`: whether an app action always asks the user
(`alwaysAskAction`, with `ALWAYS_ASK_APP_ACTIONS` and `openSecretStore`), whether it may be closed by its args
(`mayCloseByArgs`, with `CLOSED_BY_ARGS`), and its effect (`appActionEffect`, with `closedByArgs`, `CLOSED_RULES` and
`effectByArgs`), plus the name tables as member fns (`READ_CORRECTIONS`, `LOW_CHANGES`, `PERMISSION_WIDENING`,
`CARDLESS_ACTIONS`, `PLAN_ALONE_ACTIONS`, `NARROW_ONLY`). Hand Rust first (`hand/actiongate.rs`), Pruv in the same
structure (`root.pruv`), contracts pin the values. Node runs the Lair lines as the judge.

Not ported: `DESCRIPTIONS`, `describeAppAction`, `appActionHumanName`, `shellActionNotice`, `appActionInputForDisplay`
and the reason / place texts. The port returns a rule code; the host looks the texts up.

## Pieces (Lair commit 125f84be)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/app-action-descriptions.ts` tables, `openSecretStore`, `ALWAYS_ASK_APP_ACTIONS`, `alwaysAskAction` | 350-406 | `is_read_correction`, `is_low_change`, `is_permission_widening`, `is_cardless_action`, `is_plan_alone_action`, `open_secret_store`, `is_always_ask_app_action`, `is_always_ask_tail`, `always_ask_action` |
| same file, `NARROW_ONLY`, `CLOSED_RULES`, `CLOSED_BY_ARGS`, `mayCloseByArgs`, `closedByArgs`, `effectByArgs`, `appActionEffect` | 425-584 | `is_narrow_only`, `is_open_account`, `closed_rule_index`, `may_close_by_args`, `closed_by_args`, `closed_rule`, `effect_by_args`, `app_action_closed_rule`, `app_action_effect` |
| `src/logic/mcp-secret-key.ts` (copied from bench/l3/secretkey, Lair 653ace14; file identical at 125f84be) | 5, 13 | `valid_mcp_secret_key` with `is_id_byte`, `is_name_bad`, `units`, `id_end`, `valid_name`, `is_oauth_kind` |
| `src/logic/request-raise.ts` (copied from bench/l3/raiseverdict, Lair cabeafa5; file identical at 125f84be) | 4-14 | `request_raised_to_change`, `changes_raised_to_change` |

The judge runs 230 lines in 5 pieces, each asserted once against the file at 125f84be by its first and last text, plus
stubs for `text` / `pick` (reason / place only) and one export line for the private tables. 27 fns in each file.

Port notes:
- `args: Record<string, unknown>` is flattened on the host into per-field params: `has_auth`, `server_auth`,
  `approval` (0 undefined, 1 'full', 2 'ask', 3 'workspace', 4 anything else incl. null), `has_account`
  (`'account' in args`), `target` (0 undefined, 1 'mcp', 2 'host', 3 other), `key: Option<String>` (Some only for a
  string), `choice_extend`, `on_not_false`, `consent` (truthy: true, 'true' or 1), `action` (0 undefined, 1 'decline',
  2 other), `seen` (raiseverdict code: 0 other, 1 true, 2 'true', 3 the number 1), `refresh_true`, `dry_run`.
- Effect codes: 0 read, 1 low, 2 change, 3 closed; `base` 'read' / 'change' is 0 / 2.
- Rule codes (`app_action_closed_rule`): 100..104 for the `closedByArgs` branches in TS order (new-chat approval
  consent, settings-proposal, set-session-approval, secret-store, set-notifications); else the `CLOSED_RULES` index
  0..27 of the first rule that matches; -1 none.
- `CLOSED_RULES` (28 rules, 42 rows) is a row table (rule index, kind, text): exact, prefix, or the account rule
  (prefix `request.account-` and not one of the three open account names). First matching row = first matching rule.
- Static `[str; N]` tables are indexed in place (`texts[k]`); binding an element to a local is refused (array_alias).
- No known differences (no KD rows): every comparison is exact byte equality or a byte prefix.

Contracts (z3): table fns only hold names in their length band; `open_secret_store` needs MCP target and the
`/oauth/client-secret` suffix; `always_ask_action` true for `request.mcp-login` and for a new-chat approval set to full,
false below the shortest name; rule codes in range and -1 for short names; secret-store with an undefined target is not
closed, with a defined target and a non-open key it is 103; `effect_by_args` in {-1, 0, 2} with skills-list refresh 2;
`app_action_effect` in 0..3, LOW only on a CHANGE base, short names keep a READ base.

## Run

```
export PRUVC_RS=<release pruvc>
python3 bench/l3/actiongate/run.py                  # structure + cases + mutants + perf
python3 bench/l3/actiongate/run.py --only cases [--seed 1] [--random 6000]
python3 bench/l3/actiongate/run.py --only mutants
python3 bench/l3/actiongate/run.py --only perf [--rounds 21] [--cells 10000,1000000]
```

`cases` needs Node 26 and the Lair checkout (`git show 125f84be:...`), or `--lair-copy DIR` holding the three `src/`
files at 125f84be. On the PC Linux lane:
`work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/actiongate/run.py --only cases --lair-copy <copy>'`.

## Results (2026-12-05)

- Structure: 27 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases (Mac; the PC lane exited 91, memory over the cap; seed 1, 6000 random): 8282 cases (T 825, A 3062, F 4395;
  effects read 1704, change 1421, low 81, closed 1189; all 33 rule codes hit), 0 unexplained differences on rs/rust
  and rs/llvm, hand and Pruv.
- Mutants 13/13 killed: 2 rejected by the verifier (`effect_low_base`, `ask_secret_suffix`), 11 by cases
  (`read_corr_name` 6, `effect_order` 106, `rule_kind_prefix` 135, `rule_account_open` 59, `rule_index` 13,
  `by_args_consent` 158, `by_args_secret_open` 8, `by_args_session_null` 2, `ask_credit_on` 4, `ask_mcp_save` 7,
  `dry_run_read` 24).

## Perf (smoke, loaded)

Mac, load average about 28, 21 rounds, hand and Pruv alternating per round; median ns per call, ratio = Pruv / hand.
M = 10,000 calls, L = 1,000,000 calls. Allocations 0/0 on every cell. Smoke only, counted in REMEAS-n.

| cell | rs/rust | rs/llvm |
|---|---|---|
| effect M | 79.96 / 53.71 = 1.489 | 48.31 / 98.12 = 0.492 |
| always_ask M | 26.7 / 28.39 = 0.940 | 40.23 / 57.91 = 0.695 |
| effect L | 96.29 / 106.04 = 0.908 | 53.24 / 74.3 = 0.717 |
| always_ask L | 52.0 / 60.7 = 0.857 | 33.14 / 37.8 = 0.877 |

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 2.5-4.6 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | effect n=10000 | 0.872 (0.852-0.895) | at or under hand |
| rs/rust | always_ask n=10000 | 1.063 (1.051-1.083) | over hand in every run |
| rs/rust | effect n=1000000 | 0.847 (0.833-0.851) | at or under hand |
| rs/rust | always_ask n=1000000 | 1.080 (1.076-1.096) | over hand in every run |
| rs/llvm | effect n=10000 | 1.015 (0.982-1.048) | noise band (over median) |
| rs/llvm | always_ask n=10000 | 0.863 (0.807-0.944) | at or under hand |
| rs/llvm | effect n=1000000 | 0.987 (0.983-1.003) | noise band (under median) |
| rs/llvm | always_ask n=1000000 | 0.880 (0.873-0.941) | at or under hand |
