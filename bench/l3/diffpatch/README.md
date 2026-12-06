# Lair diff and changed-file text

Source: Lair `8bd72631`, `src/renderer/mention-sources.ts`.

| Lair lines | Port |
| --- | --- |
| 60, 252–256, 262–297 | `unified_diff`, including context and line offsets |
| 300–303 | `work_file_size` |
| 92, 343–348 | `turn_files_md`, including the folder-relative path |

The host provides range columns and translated text. File I/O, range
generation, sink and DOM handling stay in the host. Each entry builds its
result over borrowed inputs. The diff keeps line starts plus a sentinel at
EOF (one byte beyond EOF for an unterminated final line), so the next offset
minus one gives each line's exclusive end without its LF. The diff and file
list each take their row count from the shortest column.

Run with Node 22.13+, Python 3.9+, Rust, Clang (LLVM 22 on Linux), and a
prebuilt Pruv compiler. Set `PRUVC_RS` to select the compiler, or use the
repository's `pruvc-rs/target/release/pruvc`.

```sh
python3 bench/l3/diffpatch/run.py --only cases
python3 bench/l3/diffpatch/run.py --only mutants
python3 bench/l3/diffpatch/run.py --only perf --rounds 3
```

Without a Lair checkout, add `--lair-copy DIR` with the pinned source at
`DIR/src/renderer/mention-sources.ts`. The judge checks each excerpt line and
executes only those excerpts. `--seed` and `--random` control random cases.
Cases include SequenceMatcher line diffs and generated monotone ranges with adjacent
and empty spans, unequal gaps, and gaps of 5, 6 and 7 lines.

- **KD-1.** Stamps must contain ASCII digits on both sides of the colon. The
  spec oracle uses BigInt to detect a size above 2^53 and expects the port to
  saturate at 2^53. An unknown size is represented by -1.
- **KD-2.** Out-of-bounds and non-monotone ranges use runtime monotone
  clamping. These cases compare hand Rust and Pruv directly. Valid ranges
  are unchanged by the clamp.

The runtime judge covers complete file text, hunk grouping and headers,
line slicing, stamp parsing and saturation, and folder-relative formatting.

## Verified boundaries

- `unified_diff` is empty exactly when there are zero ranges and the inputs
  are identical. With zero ranges and differing text, the contract pins
  the EOL-only result's byte length.
- `work_file_size` returns a value in [-1, 2^53], returns -1 for staged or
  shorter-than-three-byte inputs, and returns the exact size for a valid
  three-byte stamp.
- `turn_files_md` pins the heading marker, the two newlines at the title
  boundary, the final newline, and the exact output length for zero files.
  The quantified contract for preservation of every title byte timed out
  (LMAPIX-V1 family). The Node judge checks those bytes.

The two builders have capacity preconditions for the 2^40-byte limit.
The file-list capacity sum adds an entry pass over path lengths
(LMAPGH-P1 / LMAPGF-P1 / LMAPIZ-P1 family).

## macOS checks

Both back ends matched 3,098 cases, including 66 KD-1 and 503 KD-2 cases.
Each killed four mutants, one by proof and three by output comparison.

Three-round smoke ratios (Pruv / hand, loaded Mac):

| Cell | rs/rust | rs/llvm |
| --- | ---: | ---: |
| `unified_diff` L | 0.96x | 1.03x |
| `unified_diff` M | 0.90x | 0.96x |
| `turn_files_md` M | 0.61x | 0.73x |

## PC Linux checks

Both back ends matched 3,098 cases with 0 unexplained differences, and each
killed 4 of 4 mutants.

Five-round smoke ratios (Pruv / hand):

| Cell | rs/rust | rs/llvm |
| --- | ---: | ---: |
| `unified_diff` L | 1.13x | 1.61x |
| `unified_diff` M | 0.94x | 1.00x |
| `turn_files_md` M | 0.62x | 0.68x |

All ratios here and above are smoke only, owed to REMEAS-n. The rs/llvm
`unified_diff` L cell is above 1.5x and off the gate. Its inferred, unprofiled
cause is the `line_starts` byte loop and per-line push
(LGLLVM7-O1 / LMAPAN-P2 / LMAPDV-P1 family).

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.1-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | unified_diff L | 1.150 (1.120-1.170) | over hand in every run |
| rs/rust | unified_diff M | 0.960 (0.940-0.970) | at or under hand |
| rs/rust | turn_files_md M | 0.590 (0.580-0.590) | at or under hand |
| rs/llvm | unified_diff L | 1.610 (1.570-1.620) | over hand in every run |
| rs/llvm | unified_diff M | 1.050 (1.010-1.070) | over hand in every run |
| rs/llvm | turn_files_md M | 0.690 (0.670-0.690) | at or under hand |
