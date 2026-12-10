# LMAP-DP / LMAP-AAP: ai_targets engine list and account limit flags (Lair @ dc75b4738)

The pure half of Lair's `src/backend/ai-targets-input.ts`: which engines ai_targets lists (`targetEngineIds`), whether
a target engine has an extra account (`hasDelegableExtraAccount`), which target engines have a model
(`enginesWithModel`), and the verdicts inside `aiTargetEngines` (metered, `limitsApplicable` of the default and each
extra account, the removed login's state / available / ready override). Hand Rust first (`hand/aitgtin.rs`), Pruv with
the same types and functions in the same order (`root.pruv`), contracts pin the values. Node runs the Lair lines as the
judge. LMAP-AAP re-pinned the folder from 2b94c19e and re-shaped it to enums and records.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/contracts.ts` `ENGINE_IDS` | 466 | `enum Engine`, `engine_id`, `engine_at`, `engine_pos` |
| `src/logic/engines.ts` `isRetiredEngine` | 4-6 | `retired_position`, `retired_index`; with `engine_id` copied unchanged from `bench/l3/threadslot` (LMAP-AAF) |
| `src/backend/ai-targets-input.ts` `targetEngineIds` | 26-29 | `target_engine_ids(EngineEnabled) -> Vec<Engine>` (`enabled_at` reads the record) |
| same file, `hasDelegableExtraAccount` (new at this pin) | 31-35 | `has_delegable_extra_account(EngineEnabled, Vec<AccountOwner>) -> bool` |
| same file, `enginesWithModel` | 37-41 | `engines_with_model(EngineEnabled, model, rows: Vec<ModelRow>, account_rows: Vec<ModelRow>) -> Vec<Engine>` |
| same file, `aiTargetEngines`, default account | 48-58 | `is_metered`, `default_account(Option<AuthKind>, limits_on, removed) -> DefaultVerdict` |
| same file, `aiTargetEngines`, extra accounts | 64-65 | `extra_limits_applicable(limits_on, Vec<ExtraAccount>) -> Vec<bool>` |

Not ported (host): the record assembly (spreads, optional-field presence, `ENGINE_LABELS`, the extra `kind`, which is
the `provider` flag the host already passes), and the callbacks `policyOf`, `modelAllowOf`, `modelsSourceOf`,
`loginName`, `readsLimits`, `authKind` (the host passes their answers).

The judge runs 59 lines in 7 ranges, each cut by number and checked by sha256 (`RANGES` in run.py): `contracts.ts` 466,
469 (`RETIRED_ENGINE_IDS`), 472 and 474 (the labels `aiTargetEngines` reads), `engines.ts` 4-6,
`role-policy-resolve.ts` 158 (`DEFAULT_ACCOUNT`), `ai-targets-input.ts` 26-76.

Port notes:
- `Engine` is in `ENGINE_IDS` order; the walk is `engine_at(k)` / `engine_pos(e)` and the wanted / found flags are
  `[bool; 10]` by position. `EngineEnabled` is Lair's record, one bool per engine.
- `AccountOwner` is Lair's `Pick<EngineAccount, 'engine'>`. An account whose engine string is no engine cannot be an
  `Engine`, so the host passes no row for it (Lair's `Set.has` is false for it too).
- `enginesWithModel`'s nested `.some` is two `Vec<ModelRow>` from the host (`?? []` is just no rows; row order does not
  matter). One walk per list, one string compare per row, skipped once the engine is found.
- `Option<AuthKind>`: `view.account?.kind` / `deps.authKind(..)`; None is absent, the host maps the exact strings
  `'api-key'` / `'bedrock'`, any other string is `Other`. `removed` is `engineLogins?.[id]?.removed === true`,
  `limits_on` is `readsLimits(id)`, `provider` / `provider_invalid` the truthiness of the two fields.
- `DefaultVerdict { metered, limits_applicable, removed, ready_off }`; the host builds the record from it (`removed`:
  state `'removed'`, available false; `ready_off`: ready false, readyReason `'engine-login-removed'`).
- No known differences (no KD rows): only exact `===` string compares.

Contracts (z3): `target_engine_ids` / `engines_with_model` give at most 10 engines, all enabled; all 10 when every
engine is enabled (so an always-empty `target_engine_ids` does not prove); none when no engine is enabled;
`engines_with_model` empty with no rows. `has_delegable_extra_account` is false with no accounts or no engine enabled.
`default_account` and `extra_limits_applicable` are pinned per field, both directions. Dropped by this re-shape: the
"strictly increasing" order clause (`engine_pos` returns usize and cannot be applied in a contract:
`type/call_in_contract`), now covered by cases only. The found side of `engines_with_model` is not pinned (LMAPDK-C1,
LMAPBZ-C1), so the wrong-compare mutants are killed by cases.

## Run

```
python3 bench/l3/aitgtin/run.py                  # structure + cases + mutants + perf
python3 bench/l3/aitgtin/run.py --only cases     # judged cases on rs/rust and rs/llvm
python3 bench/l3/aitgtin/run.py --only mutants
python3 bench/l3/aitgtin/run.py --only structure
python3 bench/l3/aitgtin/run.py --only perf [--rounds 41] [--cells 1000,100000]
```

`cases` needs Node 26 and the Lair repo (`$LAIR_REPO`, default `~/Projects/lair`; `git show dc75b4738:...`), or
`--lair-copy DIR` holding the four `src/` files at dc75b4738 (on a PC lane:
`python3 work/gapfix14c7/prep_lair_copy.py bench/l3/aitgtin`). Set `PRUVC_RS` to use another pruvc.

## Results (LMAP-AAP, 2026-12-10, Mac; compiler = main 8ad67d23)

- Structure: 12 fns and 7 types in root.pruv and the hand, per-fn loops / reservations / pushes equal (diff 0).
- Cases (seed 1, 4000 random): 5674 cases (T 414, W 1737, A 2514, D 1009; 1674 fixed, of which 472 added here),
  0 unexplained differences on rs/rust and rs/llvm, hand and Pruv. No KD rows.
- Mutants 14/14 killed: 10 rejected by the verifier (`target_enabled`, `want_skip`, `out_want`, `metered_bedrock`,
  `limits_removed`, `ready_off`, `extra_limits_on`, `extra_invalid`, `extra_metered`, `delegable_any_engine`), 4 by
  cases (`model_eq` 455, `model_never` 1093, `account_skip` 949, `delegable_never` 340).

## Perf smoke (LMAP-AAP, 2026-12-10, PC Linux WSL, main 8ad67d23 + this change)

One run, 21 alternating rounds, WSL 1-min load about 5.4. Ratio = Pruv / hand. Memory is Pruv / hand allocations and
peak heap bytes of one call. Max RSS was equal on every cell (the process floor, 11.6 MB).

| cell | rs/rust time | rs/rust allocs, peak heap | rs/llvm time | rs/llvm allocs, peak heap |
|---|---|---|---|---|
| engines_with_model M (1,000) | 1.028 | 4/4, 24/24 | 1.085 | 6/4, 192/24 |
| engines_with_model L (100,000) | 1.207 | 4/4, 24/24 | 1.022 | 6/4, 192/24 |
| extra_limits_applicable M (1,000) | 0.847 | 1/1, 1000/1000 | 1.624 | 2/1, 25000/1000 |
| extra_limits_applicable L (100,000) | 0.839 | 1/1, 100000/100000 | 1.621 | 2/1, 2500000/100000 |
| has_delegable_extra_account L (100,000) | 0.997 | 3/3, 24/24 | 1.000 | 4/3, 192/24 |

Every cell over 1.0x has a GAPS row (LMAPAAP-P1..P7). The 1.62x cells: the rs/llvm typed entry copies
`Vec<ExtraAccount>` (24 bytes per element) on every call because the record holds an `Option<AuthKind>`; the shape is
kept.

## Perf history (LMAP-DP, i64 shapes at 2b94c19e)

### Smoke (2026-12-05, loaded)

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

### PC Linux, REMEAS-5, K=5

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
