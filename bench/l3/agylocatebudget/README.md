# LMAP-AJJ: Worker binary discovery budget

This piece ports the signed budget expression at line 72 of Lair's
`src/backend/agy-worker.ts`, with the cap from `src/backend/engine-locate.ts`
line 205. The scalar takes integral milliseconds: timeout in [0, 10^15]
and both clock samples in [-10^15, 10^15]. The two signed subtractions
are exact in that range. Negative budgets remain negative, and clock
rollback may increase the budget up to the 5000 ms cap.

**Redesign.** The Rust scalar keeps the signed subtraction order and
selects the lesser of the remaining timeout and the cap. It has O(1)
time and storage and does not allocate. The host samples the clock,
handles validation and cancellation, and owns timeout errors and
binary discovery. No intentional divergences from the oracle.

**Judge.** Run on Linux with the release compiler, Rust, LLVM and Node.
Use `run.py --lair /path/to/lair` or `--lair-copy /path/to/pinned-tree`
containing the three full blobs named in the runner. The harness verifies
the hashes before executing the pinned JS. `--oracle-only` checks the
original JS and mutant kills. `--show-entries` prints generated entry and
body shapes.

Seed `0xa72d4253` generates 20,000 mixed triples near the decision
boundaries and across the full integral domain. The judge checks full
scalar results and replays each lane through the original worker prefix
with a scripted clock and a recording finder. The finder stops on a
private marker. The judge checks exact budget delivery, timeout at a
nonpositive budget, and no second clock read or finder call after initial
cancellation. The harness uses synthetic inputs and invokes no real
engine or account.
