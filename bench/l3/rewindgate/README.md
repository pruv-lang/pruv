# LMAP-HA: rewindgate

The decision half of `src/backend/inputs/rewind.ts` at Lair `16373fdf`: input gates for branch creation and for restore plan, run, undo and trashed results. Pruv base commit: `9522d0cd`.

- `hand/rewindgate.rs` and `root.pruv` take the same inputs and have the same control flow. The Pruv contracts pin the first rejection code, the path and array limits, the field picked by a restore plan, and the reason cut point (UTF-16 units and char boundary).
- `judge.mjs` sends each request to the real `REWIND_INPUTS`; the branch input code is computed independently in the order of the original checks. The source excerpts are `inputs/common.ts` lines 22, 28-29, 39, 42, 89-91, 94, 97-98, 100, 107, 115, 119, 123, `requests/common.ts` line 71 and `shared/contracts.ts` lines 472, 671. The field validators this piece needs from `common.ts` are written here as part of the gates.
- `harness.rs` runs hand Rust and Pruv on the same inputs. `run.py` checks the pinned source lines, compares the structure, builds and runs both back ends, runs the mutants and measures performance.

Valibot, `unknown` property reads, engine / model / effort validation and result object spreads stay in the host. Field states and kinds are integers, and array checks stop at the first bad element. The core borrows UTF-8 strings and counts length limits in UTF-16 units, as the original does.

## Known differences

- KD-1. When the 500th UTF-16 unit of a reason falls inside a supplementary character, the whole character is dropped. TS keeps the leading surrogate.
- KD-2. TS array checks skip holes. The judge host removes holes and applies length limits to the original array; the core receives a dense vector.

## Proof gap

`reason_cut` has no per-byte UTF-8 validity facts for its `str` parameter (LMAPFR-G2 family), so the verifier allows inputs where every lead byte counts two units. Two derived properties are therefore not stated: `len(s) <= 500 ==> result == len(s)` and `result < len(s) ==> result >= 499`. The four remaining `ensures` still determine the result: it is a char boundary, its prefix is within 500 units, and if it is not the end, the next character would exceed the limit. The code is not changed to work around the gap.

## Running

From the repository root. By default the original source is read with `git show 16373fdf:<path>` from the Lair checkout. `--lair-copy` reads it from a copy instead; Valibot is read from the copy's or the Lair checkout's `node_modules`. For a PC run the copy must be an untracked folder outside `work/`, deleted afterwards.

```sh
python3 bench/l3/rewindgate/run.py --lair-copy bench/l3/rewindgate/_lair --rounds 11
python3 bench/l3/rewindgate/run.py --only cases --seed 2 --random 1000
python3 bench/l3/rewindgate/run.py --only mutants
python3 bench/l3/rewindgate/run.py --only perf --rounds 11 --cells M,L
```

## Results

PC Linux, seed 1: 3,604 cases pass on rs/rust and rs/llvm with 0 unexplained differences. All 8 mutants are killed on both back ends: the verifier rejects 7, and the attachment id limit mutant changes 26 results. The normalized structure diff between hand Rust and Pruv is 0.

Smoke, PC Linux: medians of 11 rounds after warm-up, with alternating run order. The ratio is Pruv time / hand Rust time. Both sides allocate 0 times per round in every cell. These are not counted numbers; REMEAS measures those.

| Cell | Input | rs/rust | rs/llvm |
| --- | --- | ---: | ---: |
| M | 1,000,000 `branch_input_code` calls | 0.958x | 1.005x |
| L | `overwrite_ok` over 5,000 paths | 1.016x | 1.027x |

The hand Rust byte walks widen each byte to `i64` and use an `i64` counter, the same shape as the Pruv (see LMAPEV-P1); the ratios are against that shape.
