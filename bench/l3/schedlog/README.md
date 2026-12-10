# Schedule local log

This bundle ports pagination and visible-row planning from Lair commit
`dc75b47387aa08588e86098859d61bbf3e1d59a4` (pin `dc75b4738`),
`src/renderer/schedule-local-log.ts`. The Pruv workspace base is `d4b26cd2`.

| Lair piece | Port |
| --- | --- |
| `keyOf` (138), `effectKeyOf` (139), `timeOfLog` (141) | Host supplies keys and timestamps |
| `mergeFirst` (146–153), `mergeMore` (155–159) | `merge_first`, `merge_more` |
| `heldFrom` (187–190), `floorOf` (193–197) | `held_from`, `floor_of` |
| `visibleRows` (199–209) | `visible_rows` |
| `labelOf` (213–216) | Host supplies `Effect.label` |
| `groupEffects` (218–227) | `group_effects`, `joins`, `continues` |
| `KNOWN_EFFECTS` (274–276), `effectLine` (417–451) | Not ported: host rendering |

## Shapes

- `merge_first(old, new, old_next, new_next) -> Page { from, next }`: the kept
  older rows are `old[from..]` (`from == len(old)` when none are kept).
- `merge_more(old, new) -> Vec<usize>`: indexes of the fresh rows of the new
  page. Its next offset is the new page's, which the host already holds.
  Repeated fresh keys in the new page are retained, as in Lair.
- `visible_rows(effects_only, run_at, runs, effects, effect_stream) ->
  Vec<Shown>`. Runs are their times (`endedAt` or `toAt`). Effects are
  `Effect { at, action, label, result }`; `label` is `detail.label` when it is a
  string and empty otherwise. `Stream { more, failed }` says whether a next
  offset exists and whether the last read failed.
- `Shown { source, index, fold }`: `index` points into the runs or the effects.
  A group is a `Lead(count)` row (the newest effect) followed by its
  `count - 1` `Member` rows. Members stay in the flat result because a nested
  Vec result is not available yet; the host drops `Member` rows from the visible
  list and reads them to render the group.

The host performs `Date.parse` and supplies valid i64 milliseconds. Invalid
dates and ill-formed UTF-16 are outside the input domain. Page requests, local
summaries and DOM rendering belong to the host.

## Structure

Hand Rust and Pruv have the same functions in the same order: `key_set`,
`merge_first`, `merge_more`, `held_from`, `floor_of`, `row_at`, `stable_order`,
`same_outcome`, `joins`, `continues`, `group_effects`, `visible_rows`.
Differences: 0. Pruv also has two contract-only predicates (`runs_hold`,
`effects_hold`), and `stable_order` takes the two streams for its contracts
only (unused in the hand version). Both sides keep the same bottom-up merge
sort over row positions (a position in runs followed by effects, as in Lair's
concatenated array).

## Running

Use Python 3, Node 22.13 or later with `stripTypeScriptTypes`, Rust, Clang for
LLVM, and a built `pruvc-rs`. Set `PRUVC_RS` for an existing compiler binary
outside the standard release path and `PRUV_CLANG` to select Clang.

```sh
python3 bench/l3/schedlog/run.py --lair-copy path/to/pinned-copy
python3 bench/l3/schedlog/run.py --lair-copy path/to/pinned-copy --only cases --hand-only
python3 bench/l3/schedlog/run.py --only perf
```

The pinned directory must contain `src/renderer/schedule-local-log.ts` from the
named commit. Without `--lair-copy`, the driver reads the file with `git show`
from the local Lair checkout. No Lair source is stored here: the judge cuts
three line ranges from the pinned file, checks each by line count and sha256
prefix, and evaluates them. The default run covers 2,228 cases (228 fixed, among
them every control character U+0000–U+001F in keys, actions and labels), eight
mutants on each backend and five smoke cells per backend.

## Verification scope

Proved:

- `merge_first`: `from` is in range, a non-empty kept suffix starts after row 0
  and takes the old offset, otherwise the new offset is used.
- `merge_more`: indexes are in range and strictly increasing.
- `visible_rows`: effects-only keeps every effect in input order; all-rows
  results are in range and at or above the inclusive floor; with no effects and
  no held run stream every run is shown; every `Member` follows a `Lead` or
  `Member` effect row; every `Lead` has a count of at least 2.

Not proved, checked by the cases:

- Key-based selection and its exact count (LMAPFU-V1 / LMAPDT-G2 family).
- The exact all-rows length: it depends on the text test for `local-command`,
  and contracts cannot compare strings (`type/eq_type: collections cannot be
  compared with ==`, LMAPBZ-C1).
- Time order of the all-rows result, stable ties, and which effects join a
  group.

## Results (2026-12-10)

All 2,228 cases match on hand Rust, `rs/rust` and `rs/llvm`. All eight mutants
are killed on both backends: seven by the cases, and grouping across a run row
by the verifier.

Smoke only (PC Linux, tree `d4b26cd2` plus this change, 15 alternating rounds,
load 0.6–0.8). Ratios and alloc counts are Pruv / hand.

| cell | rs/rust time | rs/rust allocs, peak heap | rs/llvm time | rs/llvm allocs, peak heap |
|---|---:|---|---:|---|
| merge_first 50+50 | 1.005 | 5/5, 1.00 | 0.531 | 3/5, 4.62 |
| merge_first 500+500 | 1.015 | 9/9, 1.00 | 1.059 | 7/9, 4.70 |
| visible_rows 50+50 | 0.725 | 9/9, 1.00 | 0.936 | 10/9, 1.93 |
| visible_rows 500+500 | 0.784 | 12/12, 1.00 | 1.025 | 13/12, 1.92 |
| group 500 | 1.085 | 2/2, 1.00 | 1.388 | 3/2, 2.60 |

Max RSS is within 0.1% in every cell. The `rs/llvm` heap cost comes from the
runtime string set (merge cells) and the per-call host view of `Vec<Effect>`
(visible and group cells). Every cell above 1.0 is recorded as a language gap.

## History: REMEAS-7 (pin `8bd72631`, flat integer packets, main `24a2956d`)

Measured 2026-12-06, 15 rounds, K=5. These cells used the earlier signatures.

| back end | cell | ratio |
|---|---|---|
| rs/rust | merge_first 50+50 | 1.034 |
| rs/rust | visible_rows 50+50 | 0.815 |
| rs/rust | merge_first 500+500 | 1.038 |
| rs/rust | visible_rows 500+500 | 0.887 |
| rs/llvm | merge_first 50+50 | 0.527 |
| rs/llvm | visible_rows 50+50 | 0.679 |
| rs/llvm | merge_first 500+500 | 1.676 |
| rs/llvm | visible_rows 500+500 | 0.823 |
