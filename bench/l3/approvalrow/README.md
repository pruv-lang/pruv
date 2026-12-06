# Approval rows (LMAP-GC)

This ports the decisions in Lair `src/logic/approval-rows.ts` at `2572645e`.
`is_tool_kind` tests activity codes 3 through 8. `candidates` returns the
indices of accepted automatic approvals. `unlisted` keeps the candidates
that lack a matching tool row or are superseded by a later approval.
`shown` exposes the underlying presence and identity check.

The host supplies aligned columns, maps missing arrays to empty columns,
and maps missing item IDs to empty UTF-8 strings. Each approval object
occupies its own position. The last-index table includes every approval
with a nonempty item ID.

From the repository root, run `python3 bench/l3/approvalrow/run.py` with
pruvc-rs, rustc, Clang, and Node available. Set `PRUVC_RS` to override the
compiler path. The judge reads `src/logic/approval-rows.ts` from
`~/Projects/lair` at `2572645e`; without that checkout pass `--lair-copy DIR`,
a directory holding the file at the same relative path.
Use `--only cases` or `--only mutants` to select a check. Run
`--only perf` on the PC Linux lane for a smoke comparison.

One shape difference from the hand Rust: it keys the set and map by borrowed
`&str`, while Pruv copies each key (`own`) because `set_insert` and
`map_insert` take owned `String` keys (LMAPDO-G1, LMAPEX-P1).

Proofs cover kind and shown boundaries, exact candidate selection, and
unlisted ordering and membership, including the all-empty-ID boundary.
The Lair judge and mutants cover set membership and last-write semantics.

## Status

PC Linux: 4,443 fixtures (seed 1) and 27,065 (seed 77, random 3000) per backend,
0 differences; 5/5 mutants killed. Performance is smoke only, owed to REMEAS-n.

## Perf (PC Linux, REMEAS-2, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | unlisted-L | 2.059 (2.034-2.086) | over hand in every run |
| rs/rust | unlisted-M | 1.537 (1.507-1.545) | over hand in every run |
| rs/rust | shown-M | 0.998 (0.995-1.007) | noise band (under median) |
| rs/llvm | unlisted-L | 4.354 (4.308-5.039) | over hand in every run |
| rs/llvm | unlisted-M | 1.929 (1.910-1.953) | over hand in every run |
| rs/llvm | shown-M | 0.996 (0.993-1.006) | noise band (under median) |

## Perf (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 9.4-10.4 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | unlisted-L | 1.001 (0.998-1.009) | noise band (over median) |
| rs/rust | unlisted-M | 1.517 (1.486-1.523) | over hand in every run |
| rs/rust | shown-M | 0.996 (0.982-1.017) | noise band (under median) |
| rs/llvm | unlisted-L | 3.534 (3.388-4.151) | over hand in every run |
| rs/llvm | unlisted-M | 1.946 (1.933-1.967) | over hand in every run |
| rs/llvm | shown-M | 1.002 (0.997-1.009) | noise band (over median) |

## Perf (PC Linux, REMEAS-8, K=5)

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 1.4-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | unlisted-L | 1.008 (0.984-1.012) | noise band (over median) |
| rs/rust | unlisted-M | 1.541 (1.511-1.549) | over hand in every run |
| rs/rust | shown-M | 0.995 (0.987-1.002) | noise band (under median) |
| rs/llvm | unlisted-L | 3.058 (2.882-3.096) | over hand in every run |
| rs/llvm | unlisted-M | 2.172 (2.002-2.402) | over hand in every run |
| rs/llvm | shown-M | 0.999 (0.969-1.005) | noise band (under median) |
