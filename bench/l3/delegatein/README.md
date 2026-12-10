# delegatein: input-shape verdicts of Lair's delegation requests

Pinned to Lair `dc75b4738`. The port decides which field shapes each reader in `src/backend/inputs/delegation.ts`
accepts and which optional fields it keeps (with the helpers it uses from `src/backend/inputs/common.ts`,
`src/backend/requests/common.ts` and `src/shared/role-policy.ts`).

`run.py` cuts the judged lines out of the pinned sources (6 ranges, 96 lines, each asserted by number and sha256; no
Lair text is committed). `judge.mjs` strips the type annotations in Node, runs those lines with real Valibot (with
stubs for the host calls) and compares every verdict with the hand Rust and the Pruv programs.

## Scope

| Request kind | Hand Rust and Pruv |
|---|---|
| `stop-delegation`, `delegation-retry`, `delegation-release` | `stop`, `retry`, `release` -> `bool` |
| `delegation-approval` | `decision(str) -> Option<Decision>`, `approval(..) -> Option<Decision>` |
| `delegate-direct` | `direct(DirectInput) -> DirectVerdict`: `Shape`, `TargetError`, `TargetWireError` or `Read(DirectKeep)` |
| `delegation-view` | `view(..) -> Option<bool>`; the value says whether `skipConflicts` is kept |
| `delegation-change` | `change_action(str)`, `change(..) -> Option<ChangeRead>` |
| `delegation-steer-text` | `steer(..) -> bool` |

`ROLE_IDS` is `role(str) -> Option<RoleId>`. The identifier regex is a byte walk (`id_ok`). Task, folder and version
are capped at 20,000, 4,096 and 200 UTF-16 code units (`utf16_fits`); only the version must be non-empty. `mode` and
`continue` have no cap.

Out of scope: kind dispatch, building the returned objects, `parseDelegateTarget`, the language and engine lookups,
and error messages.

## Host mapping

| JavaScript input | Port input |
|---|---|
| an id field, `version` or `attemptId` that is missing or not a string | `""` (rejected the same way) |
| `task` that is not a string | `None` |
| `decision`, `action` | `decision(s)` / `change_action(s)`; not a string is `None` |
| `role`, `mode`, `folder`, `continue`: `undefined` / not a string (including `null`) / string | `TextField::Absent` / `Wrong` / `Text` |
| `timeoutMinutes`: `undefined` / not a number / number | `ValueField::Absent` / `Wrong` / `Present` |
| `skipConflicts`: `undefined` / `true` / `false` / anything else | `SkipConflicts::Absent` / `Yes` / `No` / `Wrong` |
| the result of `parseDelegateTarget`: no target / target / error / error with a wire message | `TargetOutcome::Absent` / `Kept` / `PlainError` / `WireError` |

No known verdict differences. A lone UTF-16 surrogate reaches the Rust programs as U+FFFD, which keeps the unit count
and the identifier rejection; Node still receives the original string.

## Contracts and shape

- Each simple reader returns `true` (or `Some`) if and only if every identifier check holds; `approval` returns the
  given decision.
- `view` has an exact condition and the `skipConflicts` mapping. `change` has an exact postcondition for undo,
  discard, cancel-schedule and schedule-apply; for apply it fixes what an accepted result implies and which inputs
  are accepted or rejected.
- `direct`: a failed shape check gives `Shape`; only then do the target errors apply; otherwise `Read`, with each
  keep flag set if and only if the field is present (`target`: kept).
- Length gap (LGCF-E1, LMAPKF-C1): the contracts fix the ASCII boundaries and guarantee acceptance when the UTF-8
  byte length fits. They do not state the exact unit count of multibyte text; the Node cases judge those boundaries.

`root.pruv` follows `hand/delegatein.rs` function by function and type by type (`run.py --only structure`:
0 differences over 11 types and 23 functions). Spellings the language forces:

| Pruv | Hand Rust | Gap |
|---|---|---|
| enum and record parameters by value (`f: TextField`) | `f: &TextField` | LMAPPLAN176-G1 (`ref` enum parameter refused) |
| identifier facts written out in the contract of `direct` | not applicable (contract only) | LMAPAAZ-L1 (a `str` predicate refuses a `String` value) |
| `string_eq(s, "..")` | `s == ".."` | language form |

## Running

Python 3, rustc, clang and Node with `node:module.stripTypeScriptTypes`, and a built `pruvc`. The sources come from
`git show` in `$LAIR_REPO` (default `~/Projects/lair`) and Valibot from its `node_modules`.

```sh
python3 bench/l3/delegatein/run.py                      # structure, cases, mutants
python3 bench/l3/delegatein/run.py --only structure
python3 bench/l3/delegatein/run.py --only cases         # add --hand-only for rustc and Node only
python3 bench/l3/delegatein/run.py --only mutants
python3 bench/l3/delegatein/run.py --only perf
```

On a machine without the Lair checkout, make the source tree elsewhere and pass it in:

```sh
python3 bench/l3/delegatein/run.py --make-lair-copy DIR
python3 bench/l3/delegatein/run.py --lair-copy DIR --only cases
```

`--seed` (default 2026) and `--random` (default 250) control the random cases.

## Results (2026-12-11)

Cases (Mac): hand Rust, rs/rust and rs/llvm each 4,475 cases (1,023 of them fixed boundary cases), 0 unexplained
differences.

Mutants (Mac): 10 / 10 caught. The verifier rejected nine; the Node cases caught `supplementary_one_unit`
(9 differences).

Performance smoke (PC Linux WSL, one run of 9 alternating rounds, Pruv / hand Rust; allocations and peak heap are
zero on both sides and max RSS is equal in every cell):

| Cell | rs/rust | rs/llvm |
|---|---:|---:|
| `task_ok_L` (20,000 characters) | 1.037x | 0.950x |
| `role` | 1.102x | 0.942x |
| `tiny_change` (undo) | 0.958x | 1.014x |
| `direct` (full record) | 0.991x | 1.351x |

Cells above 1.0x are recorded as GAPS LMAPABA-P1 to P4.
