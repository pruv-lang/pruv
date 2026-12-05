# panespec

Port of the reading half of Lair's `src/renderer/pane-layout-spec.ts` at commit
`85998d42` (bundle LMAP-GN): `read`, `ratioAt`, `ratiosFit`, `slots` and
`parseLayoutSpec`. Not ported (host code): `treeFromSpec`, `flatten`,
`rounded`, `shareNumbers`, `formatLayout`.

## Interface and shape

`parse_layout(text, count)` requires `0 <= count <= 16` (the only caller passes
the pane count of one pane set, capped by `PANES_MAX`). A failed parse returns
`[code]`: 1 syntax, 2 panes, 3 max, 4 ratio, in that order of precedence. A
successful parse returns 0 followed by `kind, pane, share, child_count` for each
node in preorder. Kind 0 is a numbered pane, 1 is `+`, 2 is `h`, 3 is `v`. The
root share is 0; items written without shares have share 1.

The hand Rust was written first. Both versions walk the UTF-8 bytes with one
cursor, keep a stack of open groups and parallel preorder arrays (no recursion,
no whitespace-collapsed copy), and check ratios in one reverse pass with a
per-parent suffix sum and an integer test (no f64).

## Running

From the repository root, with Node 22.13 or later, Python 3, rustc, clang for
the LLVM lane and a built `pruvc` (`pruvc-rs/target/release/pruvc` or
`PRUVC_RS`):

```sh
python3 bench/l3/panespec/run.py --only hand
python3 bench/l3/panespec/run.py --only cases
python3 bench/l3/panespec/run.py --only mutants
python3 bench/l3/panespec/run.py --smoke --rounds 3
```

The default is seed 1 with 4,000 generated cases (`--seed`, `--random`). The
judge reads the pinned sources with `git show` from the local Lair repository,
or from `--lair-copy DIR` holding `src/renderer/pane-layout-spec.ts`,
`src/renderer/pane-tree.ts` and `src/shared/session-run.ts`. It asserts the
copied parser lines against the pinned source and runs them in Node.

## Known differences

Each one is asserted by the judge on both the Lair side and the port side.

| ID | Input | Lair | Port |
| --- | --- | --- | --- |
| KD-1 | `+` wrapped in U+00A0, U+2028, U+3000 or U+FEFF | ok | syntax |
| KD-2 | `h[473065196096806:+,9007199254740991:+]` | ok | ratio |
| KD-2 | `h[9007199254740990:+,473065196096807:+]` | ratio | ok |
| KD-3 | 12,000 nested groups, complete or unfinished | `RangeError` | max, syntax |

KD-1: the port treats only U+0009..U+000D and U+0020 as whitespace. KD-2: Node
compares f64 ratios (`0.0499` and `0.9501000000000001` for these inputs); the
port compares integers. The small exact boundaries `499:9501` and `9501:499`
are accepted by both. KD-3: the TS parser recurses.

## Proof status

`root.pruv` verifies. Contracts pin ASCII whitespace, decimal saturation at
2^53, the valid share range, the integer ratio verdict, the result shape (one
code for a failure, `1 + 4n` values for success), the empty text (syntax) and a
lone `+` with count 0. Parser invariants prove that a finished tree has at most
`2 * leaves - 1` nodes, which bounds the suffix sums and the result length.
Field-by-field output, error precedence and equivalence with Lair over the whole
grammar are covered by the differential cases, not by contracts.

Mutants are built without verification so that the cases alone must kill them.

On e65 (main `93ae53e3`), PC Linux: 4,077 cases with 0 unexplained differences
for hand/Node, rs/rust and rs/llvm, and all six mutants are killed on both
back ends.

Smoke, loaded, PC Linux (5 rounds, Pruv / hand; not a gate):

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| M, 16 panes, 1,000,000 calls | 0.95-0.98 | 0.88-0.90 |
| L, deep nesting rejected | 1.01-1.04 | 1.12-1.23 |
| L, long whitespace rejected | 0.96-1.03 | 0.95-1.04 |

The counted numbers are owed to a quiet remeasure.

## Gaps

LMAPGN-G1 (candidate): e65 rejects `replace` on an element of
`Vec<(i64, i64)>` (`type/inout_argument`). It came up in a side proof attempt
with a tuple stack. The ported parser keeps node indices in both versions and
does not need it, so no function was reshaped.

```pruv
pub fn test() -> i64 ! alloc
{
    let mut stack: Vec<(i64, i64)> = vec_new::<(i64, i64)>();
    stack = vec_push::<(i64, i64)>(move stack, (0, 0));
    let old: (i64, i64) = replace(inout stack[0], (1, 0));
    return old.0;
}
```
