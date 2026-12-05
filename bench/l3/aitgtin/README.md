# LMAP-DP: ai_targets engine list and account limit flags (Lair @ 2b94c19e)

The pure half of Lair's `src/backend/ai-targets-input.ts`: which engines ai_targets lists (`targetEngineIds`), which
target engines have a model (`enginesWithModel`), and the verdicts inside `aiTargetEngines` (metered, `limitsApplicable`
of the default and each extra account, the removed login's state / available / ready override). Hand Rust first
(`hand/aitgtin.rs`), Pruv in the same structure (`root.pruv`), contracts pin the values. Node runs the Lair lines as
the judge.

## Pieces (Lair commit 2b94c19e)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/logic/engines.ts` `isRetiredEngine` | 4-6 | `retired_index(is_string, value) -> i64`, copied unchanged from `bench/l3/mcpusable` (LMAP-CB) |
| `src/backend/ai-targets-input.ts` `targetEngineIds` | 26-29 | `target_engine_ids(enabled) -> Vec<i64>` |
| same file, `enginesWithModel` | 31-35 | `engines_with_model(enabled, model, model_ids, model_engine, account_model_ids, account_model_engine) -> Vec<i64>` |
| same file, `aiTargetEngines`, default account | 42-52 | `default_account_flags(account_kind, limits_on, removed) -> i64` (bits) |
| same file, `aiTargetEngines`, extra accounts | 58-59 | `extra_limits_applicable(limits_on, provider, provider_invalid, auth_kind) -> Vec<i64>` |

Not ported (host): the record assembly (spreads, optional-field presence, `ENGINE_LABELS`, the extra `kind`, which is
the `provider` flag the host already passes), and the callbacks `policyOf`, `modelAllowOf`, `modelsSourceOf`,
`loginName`, `readsLimits`, `authKind` (the host passes their answers). Callers for context:
`src/backend/service.ts` (aiTargetEngines), `src/backend/app-action-create-host.ts` (enginesWithModel).

The judge runs 53 lines in 7 pieces, each asserted once against the files at 2b94c19e: `contracts.ts` 472
(`ENGINE_IDS`), 475 (`RETIRED_ENGINE_IDS`), 478 and 480 (the labels `aiTargetEngines` reads), `engines.ts` 4-6,
`role-policy-resolve.ts` 134 (`DEFAULT_ACCOUNT`), `ai-targets-input.ts` 26-70.

Port notes:
- Engine codes as LMAP-CB: the `ENGINE_IDS` position (codex 0, claude 1, agy 2, grok 3, opencode 4, kiro 5, qwen 6,
  gemini 7, copilot 8, cursor 9). `enabled` is the `EngineEnabled` record as 10 flags in that order.
- `enginesWithModel`'s nested `.some` over `views[id].models` and every account's `models` is two flat lists from the
  host, each id with its owning engine code (`?? []` is just no rows; row order does not matter). One walk per list,
  one string compare per row, skipped once the engine is found; found / wanted flags are stack `[bool]` of 10
  (`[bool; 10]` in the hand).
- Kind codes (`view.account?.kind`, `deps.authKind(..)`): 0 anything else or absent, 1 `'api-key'`, 2 `'bedrock'`; the
  host maps the exact strings. `removed` is `engineLogins?.[id]?.removed === true`, `limits_on` is `readsLimits(id)`,
  `provider` / `provider_invalid` the truthiness of `account.provider` / `account.providerInvalid` (per-field columns,
  LMAPAM-P1).
- Default flag bits: 1 metered, 2 limitsApplicable, 4 removed (state `'removed'`, available false), 8 policy ready
  forced false (readyReason `'engine-login-removed'`). The host builds the record from them.
- No known differences (no KD rows): only exact `===` string compares.

Contracts (z3): `target_engine_ids` / `engines_with_model` give at most 10 codes, in range, enabled, strictly
increasing; all 10 when every engine is enabled (so an always-empty `target_engine_ids` does not prove); `engines_with_model`
empty with no rows or no engine enabled. Its found side cannot be pinned from contracts (Vec<String> elements are not
readable there, LMAPDK-C1; `string_eq` is not in contracts, LMAPBZ-C1), so the always-empty and wrong-compare mutants
are killed by cases. `default_account_flags` and `extra_limits_applicable` are pinned bit by bit, both directions.

## Run

```
python3 bench/l3/aitgtin/run.py                  # structure + cases + mutants + perf
python3 bench/l3/aitgtin/run.py --only cases     # judged cases on rs/rust and rs/llvm
python3 bench/l3/aitgtin/run.py --only mutants
python3 bench/l3/aitgtin/run.py --only perf [--rounds 41] [--cells 1000,100000]
```

`cases` needs Node 26 and the Lair checkout (`git show 2b94c19e:...`), or `--lair-copy DIR` holding the four `src/`
files at 2b94c19e. On the PC Linux lane:
`work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/aitgtin/run.py --only cases --lair-copy <copy>'`.
Set `PRUVC_RS` to a release pruvc.

## Results (2026-12-05, Mac: the PC lane answered 91, memory busy)

- Structure: 5 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases (seed 1, 4000 random): 5202 cases (T 416, W 1995, A 2791), 0 unexplained differences on rs/rust and rs/llvm,
  hand and Pruv. No KD rows.
- Mutants 12/12 killed: 9 rejected by the verifier (`target_enabled`, `want_skip`, `out_want`, `metered_bedrock`,
  `limits_removed`, `ready_bit`, `extra_limits_on`, `extra_invalid`, `extra_bedrock`), 3 by cases (`model_eq` 538,
  `model_never` 1269, `account_skip` 1154).

## Perf (smoke, loaded)

One run, 21 rounds, Mac load about 8. Hand and Pruv alternate round by round; median ns per call, ratio = Pruv / hand.
M = 1,000, L = 100,000 (engines_with_model: model ids over 10 engines, half engine and half account rows; extra:
accounts). Allocations equal on every cell.

| cell | rs/rust | rs/llvm |
|---|---|---|
| engines_with_model M (1,000) | 1.020 | 1.015 |
| engines_with_model L (100,000) | 1.034 | 1.014 |
| extra_limits_applicable M (1,000) | 1.069 | 0.890 |
| extra_limits_applicable L (100,000) | 0.516 | 0.500 |

All under 1.5x: smoke only, counted in REMEAS-n. rs/llvm cells stay off the gate (LMAPDD-P1, LGLLVM7-O1 / LMAPAN-P2
per-push, LG-LLVM-9).

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.1-2.4 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | with_model n=1000 | 1.042 (1.030-1.058) | over hand in every run |
| rs/rust | extra n=1000 | 0.235 (0.228-0.312) | at or under hand |
| rs/rust | with_model n=100000 | 1.045 (1.020-1.069) | over hand in every run |
| rs/rust | extra n=100000 | 0.268 (0.263-0.280) | at or under hand |
| rs/llvm | with_model n=1000 | 1.106 (1.066-1.111) | over hand in every run |
| rs/llvm | extra n=1000 | 0.340 (0.316-0.619) | at or under hand |
| rs/llvm | with_model n=100000 | 1.155 (1.126-1.193) | over hand in every run |
| rs/llvm | extra n=100000 | 0.355 (0.345-0.378) | at or under hand |
