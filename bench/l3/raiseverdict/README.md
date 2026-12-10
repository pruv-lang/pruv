# LMAP-CI / LMAP-YZ: raise verdicts (Lair @ dc75b4738)

This bench ports two small Lair verdict files, both whole:
- `src/logic/request-raise.ts` (14 lines): `requestRaisedToChange`, `changesRaisedToChange`.
- `src/logic/approval-raise-offer.ts` (13 lines): `raiseToFullAllowed`.

Hand Rust came first (`hand/raiseverdict.rs`). Pruv follows in `root.pruv` with the same 3 enums and 3 fns in the same order. The judge is Node running the Lair lines themselves (LMAP-O form).

## Pieces (Lair commit dc75b4738)

| Lair lines | what | Port (hand and root.pruv) |
|---|---|---|
| request-raise.ts 5-8 | `requestRaisedToChange(request: unknown)` | `request_raised_to_change(kind: Option<String>, refresh_true: bool) -> bool` (hand: `Option<&str>`) |
| request-raise.ts 11-14 | `changesRaisedToChange(action: unknown)` | `changes_raised_to_change(kind: Option<String>, seen: Seen) -> bool` (hand: `Option<&str>`) |
| approval-raise-offer.ts 11-13 | `raiseToFullAllowed(kind, session, executionApproval)` | `raise_to_full_allowed(kind: ApprovalKind, settings_assistant: bool, run_as: bool, execution_approval: ApprovalMode) -> bool` |

Structure vs hand: 0 differences (`Seen`, `ApprovalKind`, `ApprovalMode` and the 3 fns; the only spelling difference is the entry type of `kind`, `&Option<String>` against `Option<&str>`).

The host reads the `unknown` values, the same in hand:
- `kind`: `Some` only when the value is a non-null object whose `kind` is a string. Null, undefined and primitives give `None`.
- `refresh_true`: `refresh === true`.
- `seen`: `Seen::True` for `true`, `Seen::TrueText` for the string `'true'`, `Seen::One` for the number 1 (`1.0` is the number 1), else `Seen::Other` (`'1'`, `'TRUE'`, `1n`, `new String('true')`).
- `settings_assistant`, `run_as`: JS truthiness of the session fields.
- `ApprovalKind` / `ApprovalMode`: one variant per union text (src/shared/approval.ts:112, src/shared/core-types.ts:2); the host maps any other text to `Other`.

Literals are compared directly in the body (STRCOPY-F1). The two `Option<String>` fns have exact contracts: `None` gives false, and `Some` is spelled as byte equalities on `some_val(kind)`, since `string_eq` is not usable in contracts (LMAPBZ-C1). `raise_to_full_allowed` has an exact `result == (...)` over the enums.

No known differences: every TS behaviour here is intent, so there is no spec judge.

Callers, for context only: src/host/request-gate.ts:145/175, src/desktop/guest-mode.ts:69, src/renderer/approval-raise.ts, src/remote/phone-shapes.ts:496/1058, src/shared/app-action-descriptions.ts:525/528, ws-client.ts:338.

## Run

```
python3 bench/l3/raiseverdict/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/raiseverdict/run.py --only mutants            # root.pruv mutants on rs/rust (verified)
python3 bench/l3/raiseverdict/run.py --only mutants --no-verify  # the same mutants judged by the cases
python3 bench/l3/raiseverdict/run.py --only perf --rounds 9    # M and L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`$LAIR_REPO`, default `~/Projects/lair`; `git show dc75b4738:<file>`), or `--lair-copy DIR` holding `DIR/src/logic/...` at that commit. The compiler is `--compiler`, else `$PRUVC_RS`, else `pruvc-rs/target/release/pruvc`. Outputs go to `work/`, which is ignored. Every run also checks the structure: the type and fn names in `root.pruv` and in hand, in order.

The judge runs 27 lines in 2 ranges (both files whole), each asserted by line number and the sha256 of the lines. The two `import type` lines are erased by Node's type stripping, so nothing is loaded.

Cases (7,772 with seed 1: 6,464 boundary + random, 1,308 fixed):
- R / G: non-objects (undefined, null, strings, a number, arrays, a String object); objects whose `kind` is each matched kind, near misses (one byte off, short, long, case, `_`, padded, NUL, non-ASCII) and non-strings; each `refresh` and `seen` value (true, false, `'true'` and its variants, `'1'`, 1, 1.0, 1 ± 1 ulp, 0, NaN, Infinity, `1n`, objects).
- F: every union kind and near miss × every mode and near miss × the session fields absent / false / true, then each truthy and falsy value for each field.
- 3,000 random objects and calls drawn from the same pools.
- Fixed: every matched name and union text with each of U+0000-U+001F, `"`, `\`, U+2028, U+2029 and U+FEFF appended and prepended, the empty text, `kind` absent / null / non-string, a null value, and 9 kinds × 3 modes × both session fields. A lone surrogate cannot reach a Rust `String`: that conversion is the host's.

Perf cells: each entry, M = 100 requests ×1000, L = 100,000 requests (each kind, near misses, each `Seen`, each approval kind and mode); one process per lane, with time, allocations, peak heap and max RSS.
