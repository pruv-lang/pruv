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
