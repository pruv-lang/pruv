# tabpinmove

This bundle ports the tab planning and saved-tab selection logic from
`src/desktop/browser/tab-store.ts` at Lair commit `8bd72631`. It uses
parallel slices in tab-map insertion order or project list order, as indicated
below. Project keys are host-assigned integer codes.

| Lair lines | Port |
| --- | --- |
| 9–10 | `max_tabs_per_project` and `max_tabs` |
| 116–120 | `project_order` filters insertion-order inputs and sorts indices stably by order |
| 122–128 | `place_changed` selects notification positions from old orders in project list order |
| 134–142 | `save_plan`, `save_pins`, `left_new`, and `same_saved` compose the saved-tab selection |
| 177–181 | `add_order` counts the project's existing tabs |
| 187–193 | `limit_code` reports 0 for no limit, 1 for the project limit, and 2 for the total limit |
| 195–203 | `pin_plan` returns the new permutation of a project list, or an empty vector on a no-op |
| 205–213 | `move_plan` returns the new permutation of a project list and `move_slot` supplies the clamp |

The host provides redacted URLs and web flags. A missing order is zero for
`project_order` and `-1` for `place_changed`. A force value of `-1` means
no forced notification. Missing saved pins are passed as an empty slice.
Tab-map updates, actual notifications, URL classification and redaction,
file I/O, timers, wire errors, and the save guards stay with the host.

## Running

Run from the checkout root. Node must provide `node:module.stripTypeScriptTypes`.

```sh
python3 bench/l3/tabpinmove/run.py --only hand
python3 bench/l3/tabpinmove/run.py --only cases
python3 bench/l3/tabpinmove/run.py --only mutants
python3 bench/l3/tabpinmove/run.py --only perf
```

The default source is read with `git show` from `~/Projects/lair` or
`LAIR_REPO`. Pass `--lair-copy DIR` for a directory containing
`src/desktop/browser/tab-store.ts` at the pinned commit. The judge checks
the extracted source verbatim at its original line numbers and runs the
pieces in a fake store. The hand lane needs Node and rustc. The other
lanes use the prebuilt `pruvc` from the Rust compiler checkout or
`PRUVC_RS`, and LLVM linking uses clang (`PRUV_CLANG` can select it).
Omitting `--only` runs both backends through cases, mutants, and perf.
Use `--seed`, `--random`, and `--rounds` to change the workload.

The perf cells alternate lane order each round. They measure a move of
12 tabs (M), a reverse-ordered list of 24 tabs (L), and equality of
eight saved URLs of about 40 bytes each (M). The report uses median
nanoseconds per call.

## Contracts and judge coverage

Contracts cover stable ordering and cardinality, exact notification and
save filters, the move clamp, closed-form splice permutations, limit
precedence, and exact saved-record equality. Pin positions are relative to
the kept list. The judge checks their exact values and exercises the
composed save path, including repeated unrestored URLs. The URL filter contract proves both membership directions, using the
original selected URLs before any append. Preservation of a pinned-first
input is covered by differential cases. The solver did not prove the
optional quantified preservation contracts.

The host supplies integral move indices and handles truncation and
non-finite values. With JavaScript `NaN`, the clamp yields `NaN`, and
`splice` inserts at zero even for an unpinned tab. The Node judge checks
that behavior against a move to integer zero, which respects the boundary.
The integer port has no NaN input.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 0.9-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | move_plan-M | 0.971 (0.962-0.990) | at or under hand |
| rs/rust | project_order-L | 0.878 (0.853-0.885) | at or under hand |
| rs/rust | same_saved-M | 0.983 (0.955-0.994) | at or under hand |
| rs/llvm | move_plan-M | 1.073 (1.067-1.141) | over hand in every run |
| rs/llvm | project_order-L | 0.609 (0.604-0.636) | at or under hand |
| rs/llvm | same_saved-M | 1.231 (1.201-1.233) | over hand in every run |
