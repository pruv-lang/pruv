# bench/l3/browser — LMAP-L: desktop browser rules

Lair source: `/Users/spica4345/Projects/lair` at commit **657ef63e** (657ef63e1320da98ee1498670afb17dae220bfff), read only.

| TS piece | file | hand Rust (`hand/browser.rs`) | Pruv (`root.pruv`) |
|---|---|---|---|
| `baselineProblem(base, meta)` | src/desktop/browser/read-diff.ts | `baseline_problem` | `baseline_problem` |
| `mostlyChanged(plan, baseLines, nextLines)` | src/desktop/browser/read-diff.ts | `mostly_changed` | `mostly_changed` |
| `takeoverBlocks(op)` | src/desktop/browser/takeover.ts | `takeover_blocks` | `takeover_blocks` |
| `secondsLeft(config, nowMs)` | src/desktop/browser/totp.ts | `seconds_left` | `seconds_left` |
| `rasterSide(value)` | src/desktop/svg-raster.ts | `raster_side` | **gap row (LG-20)** |

## How to run

```
python3 bench/l3/browser/run.py [--only cases|mutants|perf] [--seed 1] [--random 3000] [--rounds 9] [--sizes 10000,1000000]
```

- With the Lair repo present, `run.py` reads the five files with `git show 657ef63e:<file>`. On a lane without it, pass
  `--lair-copy DIR`, where DIR holds the same paths (`src/desktop/browser/{read-diff,takeover,totp}.ts`,
  `src/desktop/svg-raster.ts`, `src/shared/preview-agent.ts`) at that commit.
- Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/browser/run.py --only cases --lair-copy <dir>'`.
  The copy must sit outside `work/`, because linuxrun does not upload `work/`.
- Node cannot import the whole files (they import Electron and the app text modules). `run.py` copies the six snippets
  exactly as written (each regex must match once) into `work/lair/pieces.ts`, and `judge.mjs` runs that file. The op
  list for `takeoverBlocks` is read from the `BrowserAction` union in `src/shared/preview-agent.ts`.
- Each case line goes to the harness: `B kind bs bd br bsh ms md mr msh`, `M a r b n`, `T op`, `S period now`, `R value`.
  Strings are hex, `-` means empty. Each line returns `<hand>|<pruv>`, and `R` returns `<hand>|gap`.

## Shape

| item | TS | hand Rust | Pruv |
|---|---|---|---|
| `Baseline \| 'over' \| null` | union | `enum BaseIn { Missing, Over, Has(DiffMeta) }` | same enum |
| result | `DiffFallback \| null` | `Option<DiffFallback>` (`NoBase` = 'none') | same (`None` is a keyword in Pruv, hence `NoBase`) |
| check order | none, limit, session, doc, restore, share | `match` + four early returns in that order | same |
| id compare | `!==` | `same` byte loop | `same` byte loop with a full `ensures` |
| `Math.max` ×2 | | two `let mut` + `if` | same |
| `OPEN_OPS` Set | local table | `!(same(..) \|\| ...)` over the 5 words | same |
| `Math.floor(nowMs/1000)` | float | `now_ms / 1000` (i64, `now_ms >= 0`) | same |
| `rasterSide` | `Math.round` | `f64::round` (equal on the domain, see below) | none (LG-20) |
| borrows | | `&BaseIn, &DiffMeta, &str` | generated Rust: `&BaseIn, &DiffMeta, &str` |
| allocations | | 2 `String` per `problem_test` | 2 `string_from` per `problem_test` (allocs/round equal) |

Structure diff vs hand Rust: 0.

Contracts pin the boundary values exactly:
- `baseline_problem`: each `is_variant` state maps to its result, and the first differing field (in order) maps to its
  fallback. All fields equal gives `None`.
- `mostly_changed`: `result == (max*2 > both line counts)`, written out with no max.
- `takeover_blocks`: `result == !(op is one of the five words)`. LG-2 (no `==` on str literals in contracts) means each
  word is pinned byte by byte.
- `seconds_left`: `result == period - (now_ms/1000) % period`, and `1 <= result <= period`.

Domains, from the `requires` clauses and the callers:
- `period` is 15..120 (the parser).
- `0 <= nowMs <= 2^53` and whole ms (`Date.now()`).
- Line counts and lengths are within 0..2^40.
- `rasterSide` gets a finite value.

## Intent / bug / accident

- **Intent:**
  - The check order.
  - Fewer than half the lines changed means the diff is used.
  - The five open ops pass while a person holds the tab.
  - `secondsLeft` is 1..period and never 0.
  - `rasterSide` gives an even side of at least 2.
- **Accidents, kept (they match, so there is no known difference):**
  - `secondsLeft` divides in floats. Up to 2^53 the floor equals i64 division, and the cases at 2^53-1, 2^53 and 2^52+1
    agree.
  - JS `Math.round` takes a half up, while Rust `round` takes it away from zero. They differ only for negative halves,
    and those clamp to 2 either way. The cases at -4.5, -0.0 and -1 agree.
- **Bugs:** none found.
- **Known differences:** none.
- **Out of domain (not judged):**
  - NaN or ±Infinity for `rasterSide`. TS returns NaN for NaN.
  - Negative or fractional `nowMs`.
  - `period` outside 15..120.
  - Lone-surrogate session ids (Rust `str` cannot hold them).

## Gaps

- **LG-20:** there is no f64 round/floor built-in, so `rasterSide` has no Pruv cell. Hand Rust and the judge cover it
  (3031 gap rows per back end). This is not worked around.
- **LG-2:** the `takeover_blocks` contract pins words byte by byte.
- **LG-4:** there is no cross-object inlining on LLVM, so the harness calls into the Pruv object cannot be inlined. See
  the perf section.

## Results (2026-12-04, PC Linux lane)

- **Cases:** 16659 per back end (B 3288, M 6189, T 1039, S 3112, R 3031). rs/rust and rs/llvm both have 0 unexplained
  differences.
- **Mutants:** all 12 are killed, all by the verifier.
  - 11 fail `ensures`: session_skip, doc_first, share_vs_restore, over_none, half_ge, lines_next_only,
    changed_added_only, downloads_blocked, handoff_prefix, seconds_ceil, seconds_zero.
  - same_len_only fails `invariant_preserved`.
- **Perf:** median of 9 rounds, ratio = Pruv / hand, allocs per round equal in every cell.

| cell | rs/rust M (1e4) | rs/rust L (1e6) | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| problem | 0.997 | 1.007 | 1.215 | 1.211 |
| mostly | 1.651 | 0.978 | 2.318 | 1.234 |
| seconds | 1.005 | 1.018 | 1.085 | 1.091 |
| takeover | 0.989 | 0.988 | 0.603 | 1.062 |

- The `mostly` M cell runs for about 10 µs, which is too short to read.
- The llvm `problem` and `mostly` cells are about 1.2× at L. This is LG-4: the harness calls a separate object that
  cannot be inlined. It is noted, not worked around.
- The lane shares the PC with other slots, so these numbers are not from a proven quiet lane.
