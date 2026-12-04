# LMAP-CI: raise verdicts (Lair @ cabeafa5)

This bench ports two small Lair verdict files, both whole:
- `src/logic/request-raise.ts` (14 lines): `requestRaisedToChange`, `changesRaisedToChange`.
- `src/logic/approval-raise-offer.ts` (13 lines): `raiseToFullAllowed`.

Hand Rust came first (`hand/raiseverdict.rs`). Pruv follows in `root.pruv` with the same 3 fns in the same order. The judge is Node running the Lair lines themselves (LMAP-O form).

## Pieces (Lair commit cabeafa5)

| Lair lines | what | Port (hand and root.pruv) |
|---|---|---|
| request-raise.ts 5-8 | `requestRaisedToChange(request: unknown)` | `request_raised_to_change(kind_is_string: bool, kind: str, refresh_true: bool) -> bool` |
| request-raise.ts 11-14 | `changesRaisedToChange(action: unknown)` | `changes_raised_to_change(kind_is_string: bool, kind: str, seen: i64) -> bool` |
| approval-raise-offer.ts 11-13 | `raiseToFullAllowed(kind, session, executionApproval)` | `raise_to_full_allowed(kind: str, settings_assistant: bool, run_as: bool, execution_approval: str) -> bool` |

The host reads the `unknown` values and passes codes, the same in hand:
- `kind_is_string`: the value is a non-null object whose `kind` is a string. Null, undefined and primitives give false.
- `refresh_true`: `refresh === true`.
- `seen`: 0 other, 1 `true`, 2 the string `'true'`, 3 the number 1. `1.0` is the number 1, so it is 3. `'1'`, `'TRUE'`, `1n` and `new String('true')` are 0.
- `settings_assistant`, `run_as`: JS truthiness of the session fields.
- `kind` and `execution_approval` of `raiseToFullAllowed` are union texts, passed as they are.

Literals are compared directly in the body (STRCOPY-F1). Contracts spell them as byte equalities, since `string_eq` is not usable in contracts (LMAPBZ-C1). Each contract is an exact `result == (...)`, so it pins both true and false.

No known differences: every TS behaviour here is intent, so there is no spec judge.

Callers, for context only: src/host/request-gate.ts:145/175, src/desktop/guest-mode.ts:69, src/renderer/approval-raise.ts, src/remote/phone-shapes.ts:495/1053.

## Run

```
python3 bench/l3/raiseverdict/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/raiseverdict/run.py --only mutants            # root.pruv mutants on rs/rust (verified)
python3 bench/l3/raiseverdict/run.py --only mutants --no-verify  # the same mutants judged by the cases
python3 bench/l3/raiseverdict/run.py --only perf --rounds 41   # M and L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show cabeafa5:<file>`), or `--lair-copy DIR` holding both files at that commit. Outputs go to `work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge runs 27 lines in 2 ranges (both files whole), each asserted by line number, first line and hash. The two `import type` lines are erased by Node's type stripping, so nothing is loaded.

Cases (6,464 with seed 1):
- R / G: non-objects (undefined, null, strings, a number, arrays, a String object); objects whose `kind` is each matched kind, near misses (one byte off, short, long, case, `_`, padded, NUL, non-ASCII) and non-strings; each `refresh` and `seen` value (true, false, `'true'` and its variants, `'1'`, 1, 1.0, 1 ± 1 ulp, 0, NaN, Infinity, `1n`, objects).
- F: every union kind and near miss × every mode and near miss × the session fields absent / false / true, then each truthy and falsy value for each field.
- 3,000 random objects and calls drawn from the same pools.

Perf cells: each entry, M = 100 requests ×1000, L = 100,000 requests (each kind, near misses, each seen code, each approval mode).
