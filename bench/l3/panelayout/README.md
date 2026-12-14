# Pane layout text

Shadow port of Lair `83dad069e`, `src/logic/pane-layout-spec.ts`. The dependency
surface is the leaf constructor, leaf and split types, pane limit (16), and
split bounds (0.05 through 0.95). The parser, validator, tree builder and
formatter are in `root.pruv`. There are no trusted product functions.

## Run

From this directory with Node supporting `stripTypeScriptTypes`, Python 3,
an existing release pruvc, rustc and Clang with LLVM IR support:

```sh
python3 run.py --lair /path/to/lair --pruvc /path/to/pruvc --smoke
```

The defaults are `~/Projects/lair` and this checkout's
`pruvc-rs/target/release/pruvc`. Override with `LAIR_REPO`, `PRUVC` or `CLANG`.
The runner archives the three pinned files, strips TypeScript in Node and
removes the import used solely for the unused DockEdge type. It verifies
Pruv normally, emits Rust and LLVM together, and compiles the same harness
three times. All intermediate files are under ignored `work/`.

Expect 8,810 cases (7,348 accepted, 1,179 syntax, 156 panes, 16 max, 111
ratio), SHA-256 `5f609bf2614266a878dee23c38074f909cde7aa0932aa09f6d156363380c6add`
on all four streams. Each row compares the error or the entire weighted
spec, preorder tree including length-prefixed UTF-8 leaf IDs and exact
binary64 size bits, and formatted text. These traces are test-only.
Each accepted original produces another input from its TS formatting.
Of 3,675 replays, 3,673 succeed and two return panes, as expected for
missing and duplicate lookup IDs. There are no known output differences.

## Representation and scope

- A weighted item owns a boxed spec. The root's weight is one. A group owns
  its items in order. A tree owns each leaf ID and boxes both split children.
  A boolean direction means vertical when true. Display-only path and keep
  do not participate in formatting. The oracle compares bare trees with
  trees carrying both fields at every split. There is no storage migration.
- The two callbacks become borrowed string sequences. Existing pane n uses
  ids[n-1]. Each plus consumes fresh[next] and advances next during a
  left-to-right traversal. The formatter receives its own lookup order.
  Tree construction assumes successful validation and complete ID lists.
- The parser skips ECMAScript whitespace directly and consumes only ASCII
  digit runs. The f64 conversion includes overflow to infinity. Only shares
  require positive safe integers at read time. Pane checks precede the
  leaf cap and ratio checks. The count is a nonnegative integer. The test
  entry bounds count and UTF-8 text length by 2^31. Like the reference,
  recursion depends on available stack. The corpus reaches 256 levels.
- Split sizes use binary64 with left-to-right suffix sums, slack 0.0001,
  then clamping. Only the right spine in the same direction is flattened.
  Largest remainders use a stable descending sort. Totals are tried at
  100, 10,000 and 1,000,000. Only nonnegative integers reach public text,
  so decimal integer output is the JS shortest spelling. No intermediate
  float is converted to a decimal string for comparison.
- Synthetic fixtures include all JS whitespace, long Unicode text, Korean
  and emoji IDs, huge digit runs, safe shares with unsafe sums, malformed
  groups, old eight-pane layouts, 15/16/17 leaves, exact and adjacent
  slack boundaries, both chain directions, and seeded tree mutations.

## Structure and timing

The runner checks five emitted data layouts and 20 product functions
against hand Rust. It normalizes borrowed slice and borrowed vector
signatures to the same read-only sequence role. Both borrow the original
elements. It compares loop counts, boxes, collection construction, clones,
pushes, inserts and sorting. This check supplements the per-function
review. It excludes proof mirrors, catalog implementation details and
the three test adapters. Pruv adds proof and collection bounds checks.

Optional `--smoke` runs after these checks. Each fixture gets 100 warmups
and 6,000 calls per timed round with the trace disabled. Ten alternating
pairs per backend report median elapsed-time ratios against hand Rust.
Only ratios at least 1.5x are flagged. This is a loaded-machine smoke check,
with no claim about application latency.
