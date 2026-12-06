# Tab-side browser bridge decisions

The oracle executes pinned lines from Lair commit `8bd72631` in
`src/renderer/browser-bridge.ts`. The feature names come from
`src/remote/shared.ts` at the same commit.

| TypeScript symbol | Port |
| --- | --- |
| `hostTabId`, `mark`, `markLogin` | `host_tab_id`, returning only the marked ID |
| `isHostTabId` | `is_host_tab_id` |
| `hostOn`, `hostMark` | Private `host_on`, `host_mark` |
| `hostOps`, `hostTabOps` | `host_ops`, `host_tab_ops` |
| `mixedBridge` | `mixed_bridge` |
| `librarySideHost`, `tabSideHost` | `library_side_host`, `tab_side_host` |
| `moveSide`, `setLibrarySide`, `holdHostLibrary` | `move_side` with caller-supplied old and new state |
| `tabAttachBridge` | `attach_code` (0 undefined, 1 preview bridge, 2 own bridge) |
| `sourceTabId`, `strip` | `source_offset`, followed by `&id[offset..]` in the host |
| `relayFor` | `relay_code` (0 undefined, 1 web relay, 2 host relay) |
| `clearBrowserData` | `clear_side` (true selects `clearDataOnHost`) |

The host owns bridge creation and calls, state and listener registration and
dispatch, `hostSupports` and `participantMode`, and `localUrl`. It retains
the other fields on the marked records. On a mixed bridge it writes the new
state and emits `new_tab` when `MoveSide.tab` is true. `MoveSide.library`
supplies the return value. The two setters change only their respective bit.

## Structure table (hand Rust vs Pruv Rust output)

Structure differences: 0 (read from the generated rs/rust source).

| Operation | Hand Rust | Pruv Rust output |
| --- | --- | --- |
| Prefix construction | `String::with_capacity(5 + len)`, two `push_str` | Same; the capacity call goes through an inlined range-checked helper |
| Prefix check | `len >= 5` and a five-byte slice comparison | Same comparison; slice bounds are proved, so not rechecked |
| Routing and side change | Boolean branches and a two-field result | Same branches and fields |
| Source ID | Borrowed input and a `usize` offset | Same |

The public entries of the Pruv output also check the string length limit and
the `requires` of `host_tab_id`: the five prefix bytes plus the input must fit
the 2^40-byte String limit. The hand function has only Rust's own limits.

## Intent, bug, and accident

- Intent: tab routing checks a case-sensitive prefix. `sourceTabId` calls
  `strip` only for a host ID on a mixed bridge. The ASCII prefix is five
  bytes and ends at a UTF-8 boundary.
- Bug: no known discrepancy in the ported decisions. The oracle compares
  their observable results with the pinned TypeScript.
- Accident preserved: JavaScript treats both `""` and `undefined` tab IDs
  as falsy, so both select the current library side for clearing.
- Unreachable arm omitted: after the attachment guards, a browser outside
  mixed mode must be local or have a relay. The Pruv contract pins that
  fact for code 2.

## Running

From the repository root, with an existing Rust Pruv compiler, Node.js,
rustc, and clang:

```sh
python3 bench/l3/tabside/run.py --only cases
python3 bench/l3/tabside/run.py --only mutants
python3 bench/l3/tabside/run.py --only perf
```

Add `--lair-copy /path/to/tree` to read the two pinned source files directly.
Otherwise the driver uses `git show` in `/Users/spica4345/Projects/lair`.
Cases use full flag grids and seeded random samples (`--seed 1 --random 2000`
by default). Both ports are compared with the oracle on rs/rust and rs/llvm.
Each of the eight mutants must fail proof or differ from the oracle. The two
performance cells alternate lanes and report median nanoseconds per call.
Omitting `--only` runs all three checks.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 4.5-4.6 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | host_tab_id | 0.669 (0.662-0.671) | at or under hand |
| rs/rust | is_host_tab_id | 0.900 (0.878-0.939) | at or under hand |
