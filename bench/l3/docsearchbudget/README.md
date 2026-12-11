# Document search budget projection (LMAP-AKY)

`projected_chars(used, candidate_chars)` adds two native `usize` counts with
a representable-sum precondition. The result contract proves the exact sum.
The worker owns scoring, tie order, candidate storage, budget comparison and
archive I/O. It projects only below the hit cap, commits the count only upon
acceptance, and keeps that charge even when the final chunk is unavailable.
The adapter uses the existing head count in constant time and retains JS
addition for counts or sums outside its nonnegative safe-integer domain.

Run from the repository root with proof-enabled release `pruvc`, Rust, Clang
and Node supporting `stripTypeScriptTypes`:

```sh
python3 bench/l3/docsearchbudget/run.py --lair ~/Projects/lair
python3 bench/l3/docsearchbudget/run.py --lair-copy /path/to/pinned/copy --bench 6
```

Both source modes check the complete worker blob. The judge scripts archive and
scoring inputs and runs the pinned worker's message handler. It compares complete
replies and archive calls on 15 fixed and 20,000 seeded scenarios, including
numeric fallback cases and four budget mutants. The host replay and scalar
transport live in the harness. Optional smoke measures prepared pairs alone
after inspecting trusted release shapes. It reports zero in-loop allocations
and extra heap bytes separately from process peak RSS.
