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

## Perf (PC Linux, REMEAS-3, K=4) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.3-24.4 at run start (loaded: 2 of 4 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M / 16 panes / round 1 | 0.948 (0.744-0.987) | at or under hand |
| rs/rust | M / 16 panes / round 2 | 0.978 (0.920-1.008) | noise band (under median) |
| rs/rust | M / 16 panes / round 3 | 0.980 (0.936-1.065) | noise band (under median) |
| rs/rust | M / 16 panes / round 4 | 1.008 (0.985-1.021) | noise band (over median) |
| rs/rust | M / 16 panes / round 5 | 0.964 (0.906-0.966) | at or under hand |
| rs/rust | M / 16 panes / round 6 | 0.982 (0.957-1.041) | noise band (under median) |
| rs/rust | M / 16 panes / round 7 | 0.983 (0.950-0.991) | at or under hand |
| rs/rust | M / 16 panes / round 8 | 0.981 (0.955-0.985) | at or under hand |
| rs/rust | M / 16 panes / round 9 | 0.962 (0.932-0.995) | at or under hand |
| rs/rust | M / 16 panes / round 10 | 0.994 (0.973-1.006) | noise band (under median) |
| rs/rust | M / 16 panes / round 11 | 0.966 (0.931-0.970) | at or under hand |
| rs/rust | M / 16 panes / round 12 | 0.968 (0.965-0.987) | at or under hand |
| rs/rust | M / 16 panes / round 13 | 0.976 (0.955-1.002) | noise band (under median) |
| rs/rust | M / 16 panes / round 14 | 0.976 (0.907-0.996) | at or under hand |
| rs/rust | M / 16 panes / round 15 | 0.982 (0.946-1.067) | noise band (under median) |
| rs/rust | L / nesting / round 1 | 0.986 (0.788-1.009) | noise band (under median) |
| rs/rust | L / nesting / round 2 | 1.025 (0.955-1.056) | noise band (over median) |
| rs/rust | L / nesting / round 3 | 1.034 (1.004-1.043) | over hand in every run |
| rs/rust | L / nesting / round 4 | 1.046 (1.016-1.099) | over hand in every run |
| rs/rust | L / nesting / round 5 | 1.008 (0.936-1.036) | noise band (over median) |
| rs/rust | L / nesting / round 6 | 1.054 (0.992-1.165) | noise band (over median) |
| rs/rust | L / nesting / round 7 | 1.031 (0.992-1.176) | noise band (over median) |
| rs/rust | L / nesting / round 8 | 1.032 (0.917-1.050) | noise band (over median) |
| rs/rust | L / nesting / round 9 | 1.050 (1.048-1.061) | over hand in every run |
| rs/rust | L / nesting / round 10 | 1.042 (1.014-1.324) | over hand in every run |
| rs/rust | L / nesting / round 11 | 1.014 (1.003-1.175) | over hand in every run |
| rs/rust | L / nesting / round 12 | 1.004 (0.951-1.017) | noise band (over median) |
| rs/rust | L / nesting / round 13 | 1.020 (0.993-1.050) | noise band (over median) |
| rs/rust | L / nesting / round 14 | 1.016 (0.934-1.029) | noise band (over median) |
| rs/rust | L / nesting / round 15 | 1.046 (1.035-1.073) | over hand in every run |
| rs/rust | L / whitespace / round 1 | 0.992 (0.950-0.996) | at or under hand |
| rs/rust | L / whitespace / round 2 | 1.009 (0.963-1.057) | noise band (over median) |
| rs/rust | L / whitespace / round 3 | 0.999 (0.939-1.013) | noise band (under median) |
| rs/rust | L / whitespace / round 4 | 0.994 (0.837-1.006) | noise band (under median) |
| rs/rust | L / whitespace / round 5 | 0.990 (0.947-0.999) | at or under hand |
| rs/rust | L / whitespace / round 6 | 1.010 (0.974-1.052) | noise band (over median) |
| rs/rust | L / whitespace / round 7 | 0.994 (0.971-1.045) | noise band (under median) |
| rs/rust | L / whitespace / round 8 | 0.999 (0.985-1.018) | noise band (under median) |
| rs/rust | L / whitespace / round 9 | 0.994 (0.986-1.019) | noise band (under median) |
| rs/rust | L / whitespace / round 10 | 1.003 (0.991-1.073) | noise band (over median) |
| rs/rust | L / whitespace / round 11 | 1.005 (1.001-1.023) | over hand in every run |
| rs/rust | L / whitespace / round 12 | 1.000 (0.940-1.004) | noise band (under median) |
| rs/rust | L / whitespace / round 13 | 0.982 (0.820-1.000) | at or under hand |
| rs/rust | L / whitespace / round 14 | 0.999 (0.981-1.039) | noise band (under median) |
| rs/rust | L / whitespace / round 15 | 0.986 (0.922-1.096) | noise band (under median) |
| rs/llvm | M / 16 panes / round 1 | 0.883 (0.851-0.886) | at or under hand |
| rs/llvm | M / 16 panes / round 2 | 0.881 (0.847-0.902) | at or under hand |
| rs/llvm | M / 16 panes / round 3 | 0.889 (0.870-0.910) | at or under hand |
| rs/llvm | M / 16 panes / round 4 | 0.889 (0.877-0.927) | at or under hand |
| rs/llvm | M / 16 panes / round 5 | 0.873 (0.866-0.886) | at or under hand |
| rs/llvm | M / 16 panes / round 6 | 0.885 (0.846-0.901) | at or under hand |
| rs/llvm | M / 16 panes / round 7 | 0.913 (0.864-0.938) | at or under hand |
| rs/llvm | M / 16 panes / round 8 | 0.885 (0.854-0.898) | at or under hand |
| rs/llvm | M / 16 panes / round 9 | 0.879 (0.868-1.327) | noise band (under median) |
| rs/llvm | M / 16 panes / round 10 | 0.871 (0.804-0.887) | at or under hand |
| rs/llvm | M / 16 panes / round 11 | 0.893 (0.873-3.458) | noise band (under median) |
| rs/llvm | M / 16 panes / round 12 | 0.924 (0.877-1.021) | noise band (under median) |
| rs/llvm | M / 16 panes / round 13 | 0.925 (0.896-0.950) | at or under hand |
| rs/llvm | M / 16 panes / round 14 | 0.887 (0.863-0.914) | at or under hand |
| rs/llvm | M / 16 panes / round 15 | 0.857 (0.830-0.920) | at or under hand |
| rs/llvm | L / nesting / round 1 | 1.153 (1.117-1.216) | over hand in every run |
| rs/llvm | L / nesting / round 2 | 1.196 (1.119-1.265) | over hand in every run |
| rs/llvm | L / nesting / round 3 | 1.224 (1.111-1.264) | over hand in every run |
| rs/llvm | L / nesting / round 4 | 1.143 (1.132-1.155) | over hand in every run |
| rs/llvm | L / nesting / round 5 | 1.159 (1.147-1.169) | over hand in every run |
| rs/llvm | L / nesting / round 6 | 1.204 (1.172-1.343) | over hand in every run |
| rs/llvm | L / nesting / round 7 | 1.131 (0.741-1.166) | noise band (over median) |
| rs/llvm | L / nesting / round 8 | 1.255 (1.173-1.711) | over hand in every run |
| rs/llvm | L / nesting / round 9 | 1.184 (1.164-1.290) | over hand in every run |
| rs/llvm | L / nesting / round 10 | 1.266 (1.152-1.503) | over hand in every run |
| rs/llvm | L / nesting / round 11 | 1.196 (1.135-1.415) | over hand in every run |
| rs/llvm | L / nesting / round 12 | 1.162 (1.151-1.492) | over hand in every run |
| rs/llvm | L / nesting / round 13 | 1.139 (1.119-1.199) | over hand in every run |
| rs/llvm | L / nesting / round 14 | 1.195 (1.083-1.229) | over hand in every run |
| rs/llvm | L / nesting / round 15 | 1.169 (1.111-1.256) | over hand in every run |
| rs/llvm | L / whitespace / round 1 | 0.997 (0.935-0.999) | at or under hand |
| rs/llvm | L / whitespace / round 2 | 0.987 (0.964-1.011) | noise band (under median) |
| rs/llvm | L / whitespace / round 3 | 0.985 (0.969-1.174) | noise band (under median) |
| rs/llvm | L / whitespace / round 4 | 0.974 (0.816-0.998) | at or under hand |
| rs/llvm | L / whitespace / round 5 | 0.984 (0.842-0.993) | at or under hand |
| rs/llvm | L / whitespace / round 6 | 1.010 (0.966-1.574) | noise band (over median) |
| rs/llvm | L / whitespace / round 7 | 1.025 (0.981-1.084) | noise band (over median) |
| rs/llvm | L / whitespace / round 8 | 1.002 (0.859-1.008) | noise band (over median) |
| rs/llvm | L / whitespace / round 9 | 0.994 (0.984-1.218) | noise band (under median) |
| rs/llvm | L / whitespace / round 10 | 0.996 (0.958-1.002) | noise band (under median) |
| rs/llvm | L / whitespace / round 11 | 0.988 (0.971-1.284) | noise band (under median) |
| rs/llvm | L / whitespace / round 12 | 1.000 (0.981-1.020) | noise band (under median) |
| rs/llvm | L / whitespace / round 13 | 0.994 (0.815-1.008) | noise band (under median) |
| rs/llvm | L / whitespace / round 14 | 0.984 (0.914-1.007) | noise band (under median) |
| rs/llvm | L / whitespace / round 15 | 1.004 (0.982-1.665) | noise band (over median) |

## Perf (PC Linux, REMEAS-4, K=4) — superseded by REMEAS-8 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 1.1-37.8 at run start (loaded: 1 of 4 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. Rounds are pooled per shape (median within each run). These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M / 16 panes | 0.986 (0.970-1.013) | noise band (under median) |
| rs/rust | L / nesting | 1.035 (1.017-1.059) | over hand in every run |
| rs/rust | L / whitespace | 0.998 (0.970-1.027) | noise band (under median) |
| rs/llvm | M / 16 panes | 0.900 (0.871-0.911) | at or under hand |
| rs/llvm | L / nesting | 1.158 (1.128-1.178) | over hand in every run |
| rs/llvm | L / whitespace | 1.014 (0.985-1.031) | noise band (over median) |

## Perf (PC Linux, REMEAS-8, K=5)

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 1.2-2.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. Rounds are pooled per shape (median within each run). These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M / 16 panes | 0.983 (0.977-0.984) | at or under hand |
| rs/rust | L / nesting | 1.028 (1.015-1.035) | over hand in every run |
| rs/rust | L / whitespace | 1.000 (0.995-1.017) | noise band (under median) |
| rs/llvm | M / 16 panes | 0.887 (0.882-0.894) | at or under hand |
| rs/llvm | L / nesting | 1.154 (1.141-1.180) | over hand in every run |
| rs/llvm | L / whitespace | 0.993 (0.971-0.995) | at or under hand |
