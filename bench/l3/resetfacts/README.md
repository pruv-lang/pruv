# resetfacts

Port of Lair `b7af0679`, `src/backend/reset-credit-facts.ts` lines 7–62, on Pruv base `0db92413`.

## Design

- Flatten the input objects into fields and parallel window vectors. Scope and label presence are independent flags. Walk the windows once with `usize` positions, skipping scoped windows and retaining the first maximum. The host supplies integer ranks that preserve the ordering and ties of finite JavaScript percentages, alongside their display text.
- The host supplies localized reset time, expiry, and balance strings and the decimal reset-credit count. Empty display strings mean unknown. A separate original-reset presence flag distinguishes an explicit invalid date from an absent override. An empty window label remains a valid label.
- The host evaluates `resetIsNear` and provides the selected reset's signed difference in milliseconds. The port rounds positive differences and clamps to at least one hour.
- Use fixed Korean and English text tables and one owned output builder per entry. The hand Rust and Pruv versions use the same positions, branches and borrowed text.

## Running the benchmark

```sh
python3 bench/l3/resetfacts/run.py --only cases --hand-only
python3 bench/l3/resetfacts/run.py --only cases --lair-copy /path/to/lair-tree
python3 bench/l3/resetfacts/run.py --only mutants --lair-copy /path/to/lair-tree
python3 bench/l3/resetfacts/run.py --only perf --rounds 3
```

The tree supplied via `--lair-copy` must contain `src/backend/reset-credit-facts.ts` at the pinned revision. Otherwise the driver obtains that file with `git show` from the local Lair checkout. The judge checks the source digest, removes TypeScript annotations, and runs the original functions in Node with a UTC date-formatting stub and a fixture-controlled `resetIsNear` stub. `--seed` and `--random` control random coverage. The driver supports rs/rust and rs/llvm and defines seven mutants.

The judged input has up to 64 windows in equal-length columns and a signed difference within one day. Cases cover both languages, both card variants, date overrides and first-max ties, empty and scoped lists, all three named durations, label presence, the balance states, and milliseconds around the half-hour boundaries. The output builder enforces Pruv's 2^40-byte string limit. No output differences are expected within the judged range.

## Contracts and timing

| Row | Scope |
| --- | --- |
| LMAPKF-C1 | `window_name` pins the six localized names and the label and ID fallbacks. `facts_text` has a contract gap for its nonempty output, exact lines, first maximum and rounded hint. Those properties are covered by case comparison. |
| LMAPIZ-P1 / LMAPGC-P1 / LMAPEK-P1 | String vector entry checks and element reads can affect the 8-window L and with-balance M cells. |
| LMAPIW-P1 / LMAPJE-P1 / LMAPKR-P1 | Constant text construction affects both facts cells. The tiny `window_name` cell also has an owned result and an rs/llvm cross-object call. |
| LGOWNOUT-L1 / LG-26 | Flat input columns avoid owned records at entry, and integer ranks and host-formatted text avoid floating point in the port. |

Results (PC Linux, `--lair-copy` of `b7af0679`): 818 cases, 0 unexplained and 0 known differences on hand-only, rs/rust and rs/llvm. 7/7 mutants killed.

Smoke timing (5 rounds, hand vs Pruv, smoke only, owed to REMEAS-n):

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| facts_text L (8 windows) | 2.01x | 2.36x |
| facts_text with_balance M | 1.60x | 2.39x |
| window_name tiny | 1.00x | 1.10x |

The facts cells exceed 1.5x. Measured cause: the Pruv `append(take out: String, text)` helper moves the String by value through every call, while the hand version appends through `&mut String`. Changing only the hand `append` to the by-value form raised hand L from 2.37 ms to 3.27 ms (15 rounds), explaining roughly 40% of the gap. Inlining the length guard at each site so that `out = string_push_str(move out, t)` is emitted in place was tried; the first attempt was rejected for `len(vec_get::<String>(..))` operands, and the hybrid did not finish verification within 10 minutes, so it was reverted. The remainder is not attributed.
