# LMAP-AEY — budget menu row detail

This benchmark ports `rowDetail` and `detailOf` from Lair
`fc77541762ba81e87b48a98e6652b2d1523e753c`, `src/renderer/budget-size-chip.ts:25–27,37–49`.
The JavaScript judge extracts the original functions after checking all three source files byte for byte
against their pinned SHA-256 values. It calls the original `openBudget` as the menu does, so a halted
session reaches the absent-open branch even when the stored budget is unlimited.

The kernel takes a scalar size (`0` encodes unlimited), open presence, open unlimited, and separate
unit and existing limit fields in this order: time minutes, delegations, commands, reviews, checks.
The returned tuple is a flat display call. Tag 0 is the empty string, tag 1 is
`budget.size.unchanged`, and tag 2 is `budget.size.detail`. The judge reads five arguments only for
tag 2 and checks their keys and order, including `timeMinutes` projected to `minutes`. Unit and
existing limits are frozen in the judge and checked after the call. Both kernels receive scalar
values and create the local five-field copy before the raise loop.

Fixed witnesses cover each size with absent, halted, open limited and open unlimited state, plus
all-equal, one raise at each position, mixed limits and production bounds. The seeded generator
covers each size/state combination equally. It samples integral units in the pinned settings
ranges (10–1440, 1–999, 1–99, 1–99, 1–99). Existing limits include values at and near the scaled
unit, independently chosen values up to 16 times the settings maximum, and the JavaScript
maximum safe integer. Fractions, non-finite numbers and unsafe integers are outside the lane.

Run with Node 22.13+ (TypeScript stripping), Python 3, Rust, Z3 and clang:

```sh
python3 bench/l3/budgetrow/run.py --lair-copy /path/to/pinned/lair
```

Without `--lair-copy`, the judge uses the pinned Git blobs from `LAIR_REPO` or
`~/Projects/lair`. Set `PRUVC_RS` to use a prebuilt compiler. Otherwise the driver builds the
selected profile. The default runs 43 fixed and 20,000 seeded cases per backend, followed by
four source mutants compiled separately without proofs. The regular port keeps proof checking
enabled. Host requires checks use `--trust-callers` because the judge supplies the declared
domain. For performance, add `--bench 5` on a quiet Unix machine with the release compiler.
The timed cells group inputs by the three display branches. Allocation count and peak heap
cover kernel calls after input setup, while max RSS covers the child process.
