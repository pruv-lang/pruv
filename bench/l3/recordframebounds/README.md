# Recording frame bounds (LMAP-AHN)

`same_rect` accepts two optional rectangles. Both must be present and all four
fields must match to suppress a repeated move. `intersects` checks a rounded
target against one display with four strict comparisons and signed 64-bit edge
sums, preserving zero rounded extents. Rectangles retain their four signed
32-bit fields. Each function is constant time. The host owns rounding, the
display enumeration and its short circuit, and window updates.

Run `python3 bench/l3/recordframebounds/run.py --lair <checkout>`, or use
`--lair-copy <directory>` containing `src/desktop/record-window-frame.ts`.
The judge verifies the entire source blob before extracting the duplicate
check, the rounding expression and the original visibility callback. Inputs
are synthetic. The judge compares duplicate suppression, every display's
intersection and aggregate visibility on 22 fixed and 20,000 seeded cases
(seed `0xa81b4d39`), and checks seven mutants.

LLVM currently rejects the public `Option<Rect>` signature with
`codegen/small_int_unsupported`. On full LLVM rejection, the judge also
tries the unchanged intersection entry in isolation to compare its results.
That entry crosses the LLVM host boundary via one 64-bit word per field
(SPEC R-6p-9). The isolated check leaves the full LLVM lane unavailable and
does not change production types or decision logic. Timing and memory
measurement require zero structural differences.
