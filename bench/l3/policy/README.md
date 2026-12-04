# LMAP-K: backend policy flags (Lair 657ef63e)

Six small decision functions of the Lair backend, ported to Pruv. The hand Rust (`hand/policy.rs`) was written first;
`root.pruv` has the same structure. There is no IO and nothing reads settings: settings and records come in as
scalar records.

| Piece | Lair source at 657ef63e | Pruv |
|---|---|---|
| `firstRunRoute` | `src/backend/first-run-route.ts:4` | `first_run_route` |
| `runsReached` | `src/backend/schedules.ts:417` | `runs_reached` |
| `recoveryAllowed` | `src/backend/recovery-turn.ts:66` | `recovery_allowed` |
| `codexStoreBlocked` | `src/backend/codex-home.ts:209` | `codex_store_blocked` |
| `codexManagedStoreBlocked` | `src/backend/codex-home.ts:217` | `codex_managed_store_blocked` |
| `sameBudgetRef` | `src/backend/budget-ref.ts:6` | `same_budget_ref` (ids compared by the `same` byte loop, LG-6 shape) |

Lair commit: **657ef63e** (the Lair repo is read only; `run.py` reads it with `git show`).

## Boundary decoding: `null` and a missing field

In TS, `undefined` (the key is not in the record) and `null` lead to different answers. The boundary decodes them into
separate enum variants, and the contracts pin each variant exactly:

- `RouteField { Missing, Null, Set(Route) }`: `Null` gives no route; `Set(r)` gives `r`; only `Missing` is guessed
  (`step > 1 || trustedRoot present || firstRequest present` gives local).
- `StoreField { Missing, Null, Set(String) }`: `codexStoreBlocked` blocks only `Set("keyring")` and `Set("ephemeral")`
  (byte for byte). `codexManagedStoreBlocked` is false only for `Missing` and `Set("file")`. `Null` blocks.
- `runsReached`: `stop` missing and `stop.maxRuns` missing both decode to `None`. `startedRuns` missing decodes to
  `None`, which counts as 0.
- `sameBudgetRef`: `Option<BudgetRef>`. Both `None` are the same; one `None` is not.

## Run

```
python3 bench/l3/policy/run.py --only cases                      # judged cases on rs/rust and rs/llvm
python3 bench/l3/policy/run.py --only mutants                    # mutants of root.pruv (rs/rust)
python3 bench/l3/policy/run.py --only perf --rounds 21 --sizes 10000,1000000   # M/L cell vs hand
```

`cases` needs Node 26 (types stripped) and the Lair checkout to read 657ef63e with `git show`. On a lane without the
checkout, pass `--lair-copy DIR` (a folder holding the five files at 657ef63e under `src/backend/`). `judge.mjs` cuts
each `export function NAME` out of its file as written (exactly one match), so no imports run. Cases are JSON, where a
missing key stays missing and `null` stays `null`. Outputs go to `work/` (ignored).

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Control | Allocation / copies |
|---|---|---|---|
| `same` | two `&str` | one index loop | none |
| `first_run_route` | `RouteField` (Copy), step, two presence flags -> `Option<Route>` | `match`, then one `if` | none |
| `runs_reached` | two `Option<i64>` | `match`; `let mut started = 0` with an inner `match` | none |
| `recovery_allowed` | `RecoveryKind`, `RecoverySettings` (Copy, 3 scalars) | `match` with a nested `match` on `on_limit` | none |
| `codex_store_blocked`, `codex_managed_store_blocked` | `&StoreField` (payload `String`) | `match`, `same` on the payload | none |
| `same_budget_ref` | two `&Option<BudgetRef>` (two `String`s) | nested `match` | none |
| drivers `*_test` | scalars and `&str` in, code out | mutable if-chains | `codex_test`, `budget_test`: one `String` per id (the boundary record) |

Owned `String` payloads are used in both ports. Pruv does not allow an `Option` payload struct holding `str`, and a
`str` put into an enum must be a fresh string (`string_from`). The decision functions only borrow; the copies happen
once, when the driver builds the record. This is the same ownership on both sides, not a gap.

## Intent / bug / accident

- firstRunRoute. Intent: a written route (including `null`, "went back") stands; only an old record without the field
  is guessed. Accident, kept: `trustedRoot: null` and `firstRequest: null` count as present (`!== undefined`). The
  harness passes presence flags, so the port does the same. `step` outside 1..3 is not in the type; `> 1` is still
  matched for −1..5.
- runsReached. Intent: stop when the run count reaches the limit; a missing count is 0. Kept: `>=`; `stop` missing
  and `maxRuns` missing are the same. Non-integer or out-of-range `maxRuns` is rejected by validation before this
  point, so it is not generated.
- recoveryAllowed. Intent, kept exactly: account recovery is always allowed; the other four follow their setting. An
  unknown `onLimit` is invalid input and is not generated.
- codexStoreBlocked / codexManagedStoreBlocked. Intent: exact words. Kept: near misses (`Keyring`, `file `, `fil`,
  `''`, the text `null`) are not those words. For the managed check, any text other than `file` blocks, and so does
  `null`.
- sameBudgetRef. The `a === b` identity shortcut is dropped. It cannot be observed: equal references have equal ids.
  A `null` argument would throw in TS, but it is outside the type and not generated.
- No bug found, so there are no known differences.

## Known differences

None (as expected).

## LG-4 (no cross-object inlining)

Measured, not worked around. On rs/llvm, the Pruv object is linked as a separate object, so its functions are not
inlined into the Rust caller. The scalar flags lane stays at parity. The budget lane, whose calls allocate and free
Strings through the bindings, is about 1.23× hand. Allocation counts are equal, so the gap fits LG-4; this was not
confirmed by reading the machine code. On rs/rust, both lanes are at or below hand.

## Results (seed 1, 3000 random per kind; PC Linux lane)

- cases: 9537 (336 first-run grid, 96 runs grid, 60 recovery table, 27 stores, 18 budget shapes, 3×3000 random).
  rs/rust and rs/llvm: 0 unexplained differences, no known differences.
- mutants (rs/rust): 11 of 11 killed.
  - 8 rejected by the verifier (`ensures`): `null_guessed`, `step_ge`, `started_gt`, `started_one`, `account_false`,
    `managed_null_open`, `ephemeral_dropped`, `budget_session_only`.
  - 3 driver edits outside the contracts, detected by the judge: `driver_overload` 6, `driver_store_code` 2,
    `driver_trusted` 99.
- perf (PC Linux lane, CPU < 80%, 21 rounds, median; ratio = Pruv / hand; allocations equal in every cell):

| backend | lane | n=10000 | n=1000000 |
|---|---|---|---|
| rs/rust | flags | 0.894 | 0.932 |
| rs/rust | budget | 0.977 | 0.940 |
| rs/llvm | flags | 0.937 | 1.015 |
| rs/llvm | budget | 1.225 | 1.237 (LG-4) |
