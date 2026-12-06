# Pane move (LMAP-JP)

Ported from Lair `8bd72631`. In `src/renderer/pane-move.ts`, this covers
`replaceLeaf` (15–21), `moveLeaf` (27–39), `edgeAt` (42–58, band constants
9–10), and `dockFits` (93–98). From `src/renderer/pane-tree.ts`, it covers
`createLeaf` (44), `leaves` (47–50), `withChild` (66–69), `removeLeaf`
(171–179), and the required width and height rules (319–325, 328–334).
The minimums are 240 and 120 pixels and the default divider is 1 pixel (25–27).
`DOCK_EDGES` supplies the four edge names.

## Interface and host duties

- Intern pane strings as i64 IDs. Supply six equal-length columns in postorder,
  `kind, dir, size_a, a, b, pane`. A leaf has kind, dir and ratio zero and children
  -1. A split has kind 1, direction 1 (horizontal) or 2 (vertical), and pane -1.
  Both child indices precede the split. The root is the final row. The host
  supplies a proper tree with manageable depth and at most one million input rows.
- Encode `size_a` in millionths. The move copies existing ratios and sets the
  new split to 500000. Round at the host boundary if the saved ratio has greater
  precision.
- `move_leaf` consumes the six vectors and returns `Result<Tree, i64>`.
  Success appends the replacement leaves, split, and copied path rows while
  retaining existing rows. Walk from the last row to obtain the result, since
  old rows can become unreachable. An error directs the host to retain its
  original layout. Codes are 1 for fewer than two leaves, 2 for matching
  source and target, 3 for a missing ID, 4 for unchanged removal, and 5 for
  invalid arena shape, edge code, or traversal limit. The reachable-child guard
  rejects links outside the postorder range. The host owns validation of the
  node tags and fixed-point representation.
- `edge_at` takes integer pixels relative to the rectangle's left and top.
  All four coordinates and dimensions are within ±1,000,000,000. Codes are
  0 for none and 1–4 for left, right, top, and bottom in tie order. The move
  and dock entries accept codes 1–4.
- `dock_fits` takes ownership of the same six vectors. It returns false for
  an unchanged move and true for a successful move with no box. Pass the floor
  of each box dimension; this preserves the comparison against integer required
  sizes. Dimensions are at most 1,000,000,000 and the divider is an integer in
  0–1,000,000,000. Required sizes saturate at 1,000,000,001, above every admitted
  box dimension. The host supplies the current divider and box.

`paneGridBox`, `panesAround`, `paneInDirection`, and `dividerPx` remain host
operations. `leavesFitBox` uses arbitrary f64 split ratios in recursive
subdivision, so this bundle has no exact integer rule for it.

## Known differences

- **KD-1, fractional pointer geometry.** The integer entry implements the
  cross-multiplied band with an inclusive limit. The Node spec judge uses exact
  tenths for fractional fixtures. It records one difference in five fixtures:
  at origin 2^50, a relative x of 24.1 becomes 24 after floating-point
  subtraction, so Lair picks left and the exact rule returns none.
- **KD-2, fractional divider.** The host handles fractional CSS gap widths
  before calling the integer API. The Node fixture shows a horizontal two-leaf
  move with a divider of 1.5 passing at width 481.5 and failing at width 481.
  Flooring the box is valid only for integral required dimensions.
- **KD-3, stored ratios.** Millionth encoding can quantize the serialized split
  ratio. Move, edge, and dock decisions do not use the ratio. The judge compares
  output ratios in the same units, using fixtures representable in millionths.

## Proof and structure

Both back ends verify index recursion, range checks, and the full integer edge
classification. The move contract proves equal output lengths, a final split
root with in-range children, and the new half split with the requested direction
and source/target order. It also pins success and the exact wrapped root for the
canonical two-leaf arena. The required-size helper proves its leaf value and
saturation range. The Node judge checks general move success and the reachable
tree structure, leaf multiset, error codes, and dock results.

Hand Rust and Pruv use the same traversal order, append sites, and branches.
Both put the collected IDs in a one-field record to allow appending through a
mutable borrow. The direct Pruv form produced `type/immutable`,
“inout parameter ids cannot be reassigned as a whole” (GAPS.md line 360,
LMAPIY-G1 family). The record keeps the same single vector and adds no allocation.

## Run

Use Node with `stripTypeScriptTypes`, Rust, Clang for LLVM, and the
`pruvc-rs` release binary. The local compiler base was `901fe8c7`.

```sh
python3 bench/l3/panemove/run.py --only hand --random 24
python3 bench/l3/panemove/run.py --only cases --random 24
python3 bench/l3/panemove/run.py --only mutants
python3 bench/l3/panemove/run.py --smoke
```

Set `PRUVC_RS` to select the compiler and optionally `PRUV_CLANG` to select
Clang. The pinned source is read from the Lair repository at `LAIR_REPO`
(default `~/Projects/lair`). Without that repository, pass `--lair-copy DIR` with
`src/renderer/pane-move.ts` and `src/renderer/pane-tree.ts` from the pinned
commit. The runner copies the source to a temporary oracle directory and checks
each used line before evaluating the pure functions. Performance smoke
alternates hand and Pruv and reports move sizes M (8 leaves) and L (64 leaves)
and edge size M. It is scheduled on PC Linux outside the correctness gate.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-2.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | move_leaf M | 0.936 (0.926-0.953) | at or under hand |
| rs/rust | move_leaf L | 0.964 (0.951-0.982) | at or under hand |
| rs/rust | edge_at M | 1.040 (1.040-1.040) | over hand in every run |
| rs/llvm | move_leaf M | 2.184 (2.159-2.243) | over hand in every run |
| rs/llvm | move_leaf L | 1.725 (1.701-1.746) | over hand in every run |
| rs/llvm | edge_at M | 1.800 (1.800-1.840) | over hand in every run |
