# LMAP-HX box blur

Lair commit `8bd72631`, `src/logic/image-blur.ts`. The judged pieces are
`boxRadii` (19–26), `clampIndex` (28), `boxHorizontal` (31–49),
`boxVertical` (52–74), and `blurBitmap` (80–97). The comment for
`blurBitmap` starts at line 76.

`hand/boxblur.rs` and `root.pruv` implement the same sliding windows
over borrowed byte buffers. The host precomputes the ideal width, copies the
input, and owns the spare and vertical sums buffers. Scheduling and row
slicing stay with the host. The vertical pass clears its sums on every call.

Hand Rust and Pruv both round with `(2 * sum + span) / (2 * span)` for
`0 <= sum <= 255 * span`. Pruv proves that range from the exact window sum:
the loop invariants keep `sum` (and each `sums[j]`) equal to the sum over
the clamped window, and the proof-only lemmas `row_window` and `col_window`
bound a window of bytes by 255 per entry. Lemmas and invariants are erased.
`clamp_index` has no `requires` and uses statement `if` (hand is written the
same way) so that these contracts can expand it.

The kernel contracts pin lengths, `round_channel` and `clamp_index`. They do
not pin output pixels: `box_horizontal` and `box_vertical` ensures are also
true for a kernel that writes nothing. Postconditions for the first row or
left edge were tried and the solver gave up (`verify_unknown`). Output pixel
values are checked by the judge.

The loops correspond one to one. In `box_horizontal` and `box_vertical`,
Rust uses `usize` for buffer offsets and `i64` for the inclusive tap range.
Pruv uses half-open `i64` ranges throughout. Rust iterates over mutable
slots when clearing the vertical sums and writing `box_radii`, and over
values in `blur_bitmap`. Pruv indexes those slices. `clamp_index`,
`round_channel`, `lower_width`, and `split_index` have no loops.

Run from the repository root with Rust, LLVM clang, Python 3, and Node 22.13+
available.

```sh
(cd pruvc-rs && cargo build --release)
python3 bench/l3/boxblur/run.py --lair-copy /path/to/copy
python3 bench/l3/boxblur/run.py --only perf --rounds 7
```

The copy must contain the exact `src/logic/image-blur.ts` from the pinned
commit. The runner defaults to `bench/l3/boxblur/_lair` and can retrieve the
file from a sibling Lair checkout or `LAIR_REPO` when that copy is absent.
`PRUVC_RS` and `PRUV_CLANG` can select the compiler and clang binaries.
The judge validates each source line before stripping its TypeScript syntax
and exporting the internal passes for direct comparison. It compares against
the original functions and checks integer rounding exhaustively for spans
1–17 and at extremes and rounding transitions for every larger span through
511. The mutation gate runs on each backend: two mutants are rejected by the
verifier (clamped edge, horizontal window index) and two verify but are
killed by the judge (output channel, output row).

`radii.pruv` is a separate rs/rust cell. The rs/llvm radius-generation cell
is **off gate** because LLVM lacks `f64_floor` and `f64_round` lowering
(LG20-L1). The LLVM bitmap cell receives host-generated radii. The rs/rust
cell proves the output length, the range 0–223, that all radii are within
one of the first, and that every radius is positive when `ideal >= 3.0`.
The loop invariant bounds every written slot by the two candidate radii.
Hand Rust matches Pruv's generated `f64_round`. It takes the floor, rounds ties toward
positive infinity, and copies the input sign onto a zero result. The
floating-point arithmetic retains the TypeScript evaluation order.

The judge compares exact radii with Lair. The public contract leaves the
exact mapping from floating-point inputs to output radii to that
comparison. The original existential floor witness and split formula
were removed from the public postcondition. The compiler rejected
expanding a public helper there with the following diagnostic.

> function crate::lower_width cannot be expanded in a contract: its parameters are not all i64, usize, bool, arrays of i64, u8 or bool, or structs

The original floor relation
`f64(result) <= f64_floor(ideal) && f64_floor(ideal) < f64(result) + 2.0`
hit `verify_unknown`.

> solver gave up proving postcondition (line 3) in crate::lower_width (canceled)

The original `split_index` postcondition equated the result to the full
rounded formula. It hit `verify_unknown`.

> solver gave up proving postcondition (line 12) in crate::split_index (canceled); a contract over f64 arithmetic of two variables was not proved by the P18b facts or the exact query (RUST_PARITY 18): require f64_is_finite and ranges of the operands, clamp the result or branch on f64_is_finite

Adding a case for two NaNs caused the positive-radius postcondition at
the caller to time out (`solver gave up proving postcondition (line 25)
in crate::box_radii (timeout)`).

The original per-index invariant compared `f64(j)` with the computed split
and fixed the corresponding slot to the lower or upper radius. It and the
original public postcondition produced `verify_unknown` with the same
P18b diagnostic suffix.

> solver gave up proving loop invariant preserved in crate::box_radii (canceled)

> solver gave up proving postcondition (line 23) in crate::box_radii (timeout)

The performance smoke alternates lane order per round, with buffer allocation
and input copying outside the timers.

The host preserves the copy semantics for short input and non-positive sigma.
It rejects non-positive dimensions and returns the input copy for non-finite
sigma. These cases have a separate host spec in the judge. Lair can return
an empty or zero-padded array or throw for non-positive dimensions, and
positive infinity can produce NaN radii and non-terminating window loops.

## Perf (PC Linux, REMEAS-6, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06, tree df12298f (main 901fe8c7 plus the lairimport harness line), `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 54.4-77.4 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | blur_bitmap_L | 0.752 (0.670-0.873) | at or under hand |
| rs/rust | blur_bitmap_M | 0.835 (0.789-0.922) | at or under hand |
| rs/rust | box_horizontal_L | 0.778 (0.620-0.909) | at or under hand |
| rs/rust | box_vertical_L | 0.865 (0.771-1.143) | noise band (under median) |
| rs/llvm | blur_bitmap_L | 0.794 (0.726-1.002) | noise band (under median) |
| rs/llvm | blur_bitmap_M | 0.891 (0.744-1.524) | noise band (under median) |
| rs/llvm | box_horizontal_L | 0.690 (0.585-0.874) | at or under hand |
| rs/llvm | box_vertical_L | 0.925 (0.764-1.012) | noise band (under median) |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.1-9.9 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | blur_bitmap_L | 0.890 (0.855-0.895) | at or under hand |
| rs/rust | blur_bitmap_M | 0.898 (0.890-0.904) | at or under hand |
| rs/rust | box_horizontal_L | 0.791 (0.773-0.798) | at or under hand |
| rs/rust | box_vertical_L | 0.993 (0.785-1.000) | at or under hand |
| rs/llvm | blur_bitmap_L | 0.878 (0.806-0.897) | at or under hand |
| rs/llvm | blur_bitmap_M | 0.873 (0.784-0.884) | at or under hand |
| rs/llvm | box_horizontal_L | 0.786 (0.605-0.798) | at or under hand |
| rs/llvm | box_vertical_L | 0.997 (0.832-1.034) | noise band (under median) |
