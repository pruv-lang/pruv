# LMAP-HV: capture targets and clip sheet

This port covers Lair commit **08544590**: `src/desktop/capture-target.ts` lines
37–50, 70–75 and 78–105, and `src/documents/clip-sheet.ts` lines 6–19, 31–44,
46–77 and 118–134. The cell limit comes from `src/shared/board-video.ts` line 13.
The Pruv base commit is `66366d98`.

| Entry | Input and result |
| --- | --- |
| `reserved_strips` | Four integer DIP fields each for bounds and workArea. Returns `[edge, x, y, w, h]` groups in top, bottom, left, right order (0–3). |
| `parse_target` | Object flag, kind code (window/display/area = 1/2/3, other = 0), top-level keys, state and text of each field, rect keys and one finite flag for the four rect fields. Returns bad shape 0, area choice 1, window 2, display 3, strip area 4, rect area 5. |
| `fill_rect` | Writes into a 1560×920 RGBA byte buffer. Position and size are integers; `r`, `g`, `b` are `u8`. |
| `text_width` | UTF-16 code units × 12 − 2. Empty text gives −2. |
| `draw_text` | Draws the white font into the same buffer. An unsupported code point still advances x by 12. |
| `sheet_layout` | Labels and integer numbers. Returns `left, top, stripTop, labelX, labelY, boxW, boxH, numberX, numberY` per cell, or an empty vector when the list lengths differ or the count is outside 1–4. |

A parser field state is 0 for absent (`undefined` or `null`), 1 for the expected
type and 2 for any other type. The expected type is a string for the ids and
strip, and a non-array object for rect. The host reads the raw values and own
enumerable keys, and builds the target object or wire error from the result code.
`displayBounds`, Electron calls and JPEG `decode` / `drawFitted` / `encode` stay
in the host.

## Run

`root.pruv` keeps the loops, borrows and vector allocation spots of
`hand/captarget.rs`. `judge.mjs` checks a SHA-256 digest of each pinned source
line before running it in Node; the layout oracle records the original
renderer's draw arguments. `harness.rs` compares whole RGBA buffers and prints
the first differing byte. `run.py` runs both back ends and three mutants, with
work files in a temporary folder under `.build/`.

```sh
python3 bench/l3/captarget/run.py --lair-copy /path/to/pinned-lair-copy
```

It needs Node 22.13 or later, Rust, a prebuilt Pruv compiler (`PRUVC_RS`
overrides it) and the LLVM link tools. Without `--lair-copy` the pinned files
are read with `git show` from the local Lair checkout. `--seed` and `--random`
control the generated cases. `--perf --rounds 3` runs fill L, draw M and parse S,
alternating hand and Pruv order. Counted numbers are left to REMEAS-3.

## Domain and contracts

- Reserved strip fields are integer DIP within ±10¹². The host handles
  fractional DIP; the judge separately checks the exact result for a 0.25 DIP
  strip.
- Strings are valid UTF-8. The host handles JavaScript lone surrogates; the
  judge separately checks Lair's id and width behaviour for them. Numbers match
  JavaScript for safe integers; fractions and exponent forms are host domain.
- Drawing uses a full-size buffer. Coordinates are bounded by ±10¹² in
  `draw_text`, and position and size by ±2×10¹³ in `fill_rect`. Clipping follows
  the linear buffer range, not screen rows, so row spill and dropped
  out-of-range writes match the original.
- Contracts cover single and all-four strips, parser success and error
  boundaries, ASCII width, the origin pixel, empty text, a dot glyph landing on
  the origin, and layout length and fixed positions. General Unicode parsing,
  per-pixel results, label x and number box width are checked by the Node judge.
  No public `requires` checks string element lengths or `string_eq` at run time
  (LMAPEZ-C1, LMAPGH-P1, LGCFD3-F1).

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 4.9-5.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | fill_rect L | 0.153 (0.152-0.153) | at or under hand |
| rs/rust | draw_text M | 0.597 (0.591-0.604) | at or under hand |
| rs/rust | parse_target S | 0.985 (0.983-1.006) | noise band (under median) |
| rs/llvm | fill_rect L | 0.152 (0.149-0.154) | at or under hand |
| rs/llvm | draw_text M | 0.395 (0.393-0.398) | at or under hand |
| rs/llvm | parse_target S | 1.596 (1.574-1.622) | over hand in every run |
