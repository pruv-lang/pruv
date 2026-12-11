# Browser relay drag rectangle (LMAP-AGX)

This is the geometry used by the live drag drawing and the attached area in
Lair's pinned `src/renderer/browser-relay-pick.ts` (lines 114–115, callers 119
and 176). The host supplies two normalized finite points. Coordinate
normalization, event dispatch, formatting, styling and submission stay in Lair.

| Function | Hand Rust and Pruv structure | Cost |
|---|---|---|
| `js_min` | Test both inputs for zero, then use negation/addition to retain negative zero or the floating minimum otherwise. Operands and result are scalar values. | O(1) computation and storage |
| `drag_rect` | Take two point values and return one four-field record. Invoke the minimum helper twice and subtract/absolute-value each axis. No scan, buffer, heap allocation or secondary copy. | O(1) computation and storage |

A sum of two signed zeros is negative only when both inputs are negative.
Negating both inputs and the sum gives the JavaScript tie rule without changing
nonzero minima. Exact extent bit contracts fix the sign of zero as well.

Run `python3 bench/l3/relaydragrect/run.py` with the release Pruv Rust compiler,
rustc, LLVM and Node. Set `LAIR_REPO` for Git mode or use `--lair-copy PATH`
with an exact source copy. Both paths hash the entire pinned file before
extracting the expression. Supply `--perf` for the five-round quiet smoke
after correctness and the generated shape check. The harness decodes a batch
of fixed and seeded points once per process, checks the declared point range
outside the timed loop, and consumes every result. The smoke build uses the
verified compiler with `--trust-callers` so the timed port shares the hand
function’s already-normalized inputs. The default correctness build retains
entry range checks. Its
identity control measures common call and harness costs, including supplying
both point records and consuming a rectangle through the same Rust function
pointer signature. The generated LLVM entry's additional wrapper is accounted
for in the measured LLVM lane.
