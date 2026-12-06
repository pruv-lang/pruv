# Modal stack decisions

This benchmark ports the pure decisions of Lair's `src/renderer/modals.ts` at
`8bd72631`. The host supplies document membership, focus state, and numeric
element identities. It interns each named radio group by form (or root) and name.

| File | Role |
| --- | --- |
| `hand/modalstack.rs`, `root.pruv` | Matching implementations using linear scans and index vectors |
| `pruv.json` | Pruv package manifest |
| `lair-lines.ts`, `judge.mjs` | Checked excerpts and a fake DOM that executes the TypeScript decisions |
| `harness.rs`, `run.py` | Rust runners, fixtures, mutation checks and timings |

| Decision | Boundary behavior |
| --- | --- |
| Radio groups | Keep all non-radios. For each group keep its first checked member, or its first member if none are checked. Emit indexes in input order. |
| Top entry | Return the last matching document index, or −1 when none match. |
| Background | Skip the top overlay and overlay-free children. Emit unmarks in previous marked order and marks in desired order. |
| Top modal | Require top status and either no active element, body focus, or focus inside the overlay. |
| Tab | Wrap only outward at either endpoint. An empty list leaves the event alone, and a singleton wraps to itself. |
| Release | An already released closure does nothing. A non-top modal cleans up without moving focus. With a modal below, prefer contained previous focus, then its first focusable. With no modal below, delegate to the host focus resolver. |
| Focus retry | Default to six retries. Schedule only after failed focus with budget remaining. Stop on non-body focus before the next attempt, otherwise decrement the budget. |

The benchmark models visible focusable candidates and element children. The
background delta inputs are unique IDs in Set iteration order. No behavior
differences are known within those inputs. The child and background filter
contracts prove soundness and completeness of membership. Their output order
and multiplicity are checked by the judge rather than expressed in the contracts.

Run from the repository root with Node 22.13 or newer, Rust, the existing
`pruvc-rs` compiler, and Clang for LLVM linking.

```sh
export PRUVC_RS=/path/to/pruvc-rs/target/release/pruvc
python3 bench/l3/modalstack/run.py --only cases --lair-copy /path/to/pinned/lair
python3 bench/l3/modalstack/run.py --only mutants --lair-copy /path/to/pinned/lair
python3 bench/l3/modalstack/run.py --only perf --rounds 5
```

Without `--lair-copy`, the driver reads the pinned file with `git show` from the
local Lair repository. Use `--seed` and `--random` to set the fixture seed and
random batches, or `--hand-only` to compare only the hand port with Node.
An inconclusive verifier result for a mutant is tested against Node using an
unverified mutant build. The reference implementation always verifies.
Timings alternate lane order per round and report median nanoseconds per call,
or per pair for the background delta.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 4.9-5.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | radio_keep M | 0.786 (0.772-0.801) | at or under hand |
| rs/rust | radio_keep L | 0.648 (0.631-0.650) | at or under hand |
| rs/rust | block M | 1.014 (0.991-1.026) | noise band (over median) |
| rs/rust | top_in | 1.124 (1.032-1.125) | over hand in every run |
| rs/rust | tab_wrap | 1.073 (1.061-1.079) | over hand in every run |
| rs/rust | release_focus | 1.190 (1.177-1.193) | over hand in every run |
| rs/llvm | radio_keep M | 0.917 (0.902-0.929) | at or under hand |
| rs/llvm | radio_keep L | 0.904 (0.891-0.916) | at or under hand |
| rs/llvm | block M | 0.980 (0.966-0.982) | at or under hand |
| rs/llvm | top_in | 1.067 (1.049-1.067) | over hand in every run |
| rs/llvm | tab_wrap | 1.153 (1.153-1.229) | over hand in every run |
| rs/llvm | release_focus | 1.071 (1.018-1.482) | over hand in every run |
