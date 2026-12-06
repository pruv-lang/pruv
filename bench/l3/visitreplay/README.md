# visitreplay

Browser visit history replay, expiry, limits and delete selection (LMAP-KN), ported from Lair `8bd72631`,
`src/desktop/browser/history.ts`. Compiler base: `6e47e545`.

| Source lines | Ported shape |
| --- | --- |
| 19-24, 28, 93-94 | UTF-16 length and clipping computed by walking UTF-8 bytes. Constants are functions. |
| 231-232 | Takes drop flags and computes the kept row indices and their unit sum in one pass. |
| 241-243, 251-261 | Counts how many leading rows to drop from a borrowed slice. |
| 286-317 | The host parses JSON and checks URLs, then passes kind codes and per-field inputs. A map keyed by borrowed ids stores the record index of each kept visit. |
| 377-384 | Selects rows to delete by a borrowed id set, or by who / time codes. |
| 386-402 | Returns the action the host must take as a code. Clock reads, file writes, index rebuild and timers stay in the host. |

`hand/visitreplay.rs` and `root.pruv` use the same branches, loops, borrows and allocation spots. Bytes are `u8` and
byte positions are `usize`. Row positions and sums are `i64`; Rust converts a row position to `usize` to read a slice.
The host passes milliseconds as integers and keeps row unit sums within the range JS represents exactly. The wrapping
arithmetic used for the sums equals integer addition and subtraction within that range.

In `replay.out`, a non-negative value is the index of the record that supplies the final title of a kept visit. `-1` is
damaged, `-2` is the header or a consumed title, `-3` is a record not processed because the header did not match.
Expiry removes only the old leading run. Replay counts every old visit as damaged and does not register its id. Only
objects parsed after the header count into `file_lines`.

| Known difference | Judging |
| --- | --- |
| KD-1 | When a surrogate pair straddles UTF-16 unit 300, JS keeps the first unit. Pruv and Rust return the UTF-8 byte position before that character. Node finds the position by walking whole code points and also checks that the row size of a clipped title is one unit less than in JS. |

## Run

Needs Node 22.13 or later, Rust, clang and a built `pruvc-rs`. Set `PRUVC_RS` and `RUSTC` to use existing binaries.
`--lair-copy` names a directory holding `src/desktop/browser/history.ts` at the pinned revision. Without it, `run.py`
reads the pinned revision from a local Lair checkout.

```sh
python3 bench/l3/visitreplay/run.py --lair-copy /path/to/lair-copy --only mutants
python3 bench/l3/visitreplay/run.py --lair-copy /path/to/lair-copy --only cases --seed 48271
python3 bench/l3/visitreplay/run.py --lair-copy /path/to/lair-copy --only perf --rounds 7 --calls 100
```

`judge.mjs` checks the pinned source excerpts line by line. When it runs the original functions, only the replay code
records at observation points, and the delete action is observed through a stub. `harness.rs` prints the answers of both
implementations for the same input. `--only mutants` runs the baseline comparison and the mutant checks together. Perf
cells: replay of 1,000 and 10,000 records, the limit on 10,000 rows, and a medium row size input.

## Verification and open items

- PC Linux, seeds 1 and 48271, 4,599 cases each: hand Rust, rs/rust and rs/llvm have 0 differences. KD-1 covered 44
  and 59 inputs.
- On both back ends the verifier rejects the expiry-equality mutant and the limit-condition mutant. The
  rewrite-threshold mutant is caught by 2 Node cases.
- Contracts pin the expired prefix and the first kept position, the kept row count, the row count after the limit, the
  replay output length and the delete decision codes. Not proven: the minimum unit count of a general non-empty string
  (only the exact ASCII length is pinned), that the remaining unit sum is within the target for any input, and that id
  selection includes every matching row (`remove_by_ids` has no ensures that an empty result would fail). The Node
  judge compares the full results and separately asserts the remaining sum and the minimality of the drop count.
- Both byte loops walk `u8` with `usize` indexes (LMAPHE-S1).

Perf (smoke only, PC Linux, Pruv / hand Rust medians; not counted numbers):

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| replay M (1,000) | 1.00x | 1.97x (rerun 1.93x) |
| replay L (10,000) | 1.00x | 1.09x (rerun 1.16x) |
| limit_drop L | 0.99x | 1.00x |
| row_units M | 0.99x | 1.00x |

With `MALLOC_TRIM_THRESHOLD_` and `MALLOC_MMAP_THRESHOLD_` set to 4e9, rs/llvm replay M is 0.60x and replay L 1.10x:
the 2x is glibc trim / mmap churn (LGBK-L1). The rs/llvm replay M cell stays off the gate. Cells over 1.0x are owed to
REMEAS-n.

RUST_SHAPE_RESET §8 status: LMAP-KN ported and judged on both back ends; perf remeasure pending.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.0-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | replay M | 1.001 (0.978-1.016) | noise band (over median) |
| rs/rust | replay L | 1.006 (0.994-1.018) | noise band (over median) |
| rs/rust | limit_drop L | 1.003 (0.997-1.004) | noise band (over median) |
| rs/rust | row_units M | 0.999 (0.993-1.012) | noise band (under median) |
| rs/llvm | replay M | 1.853 (1.824-1.989) | over hand in every run |
| rs/llvm | replay L | 1.094 (1.081-1.170) | over hand in every run |
| rs/llvm | limit_drop L | 0.987 (0.986-0.999) | at or under hand |
| rs/llvm | row_units M | 1.000 (0.998-1.010) | noise band (under median) |
