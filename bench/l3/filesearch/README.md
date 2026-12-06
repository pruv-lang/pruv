# Workspace file search

A pure index plan for Lair's `src/backend/workspace-files.ts` at commit
`8bd72631`. The port covers constants (11–12), code-unit comparison (17),
term splitting (26), matching (59–61), candidate ranking (64–71), listing
order (76–86), and index composition (89–94). The judge also uses the original
`comparable` on line 14.

- `hand/filesearch.rs` and `root.pruv` implement the same byte search and
  bottom-up index merge. Term pairs are byte offsets into the borrowed query.
  Name hits are computed once for each candidate. The merge takes the left
  row on ties.
- `judge.mjs` checks every copied line against the pinned source, strips types
  into a generated module, and runs the excerpts in Node. The fixtures include
  all ECMAScript whitespace code points, NFD and uppercase names, backslash
  queries, ties, fractional times, both limits, and seeded random cases.
- `harness.rs` and `run.py` run the hand Rust lane, verified Pruv backends,
  mutation cases, and short timing cells.

## Host boundary

The host normalizes names, paths and query to NFC, then applies locale
lowercase and swaps the platform separator to slash. It also replaces
backslashes in the query before normalization. The judge sets the platform
separator to slash and computes these columns in the same Node process as
the reference. Pass each original relative path's UTF-16 code-unit length
as `units`. Rank original relative paths by `localeCompare` followed by
`byCodeUnits`, giving equal strings equal rank. Use the same locale for the
host operations as for the listing being modeled.

For finite `mtimeMs`, reinterpret the f64 bits as signed i64. For negative
values use `-(bits & 0x7fffffffffffffff)`, which gives both signed zeros
the same key. The recent sort compares these keys directly. A plan from
`pick_candidates`, `finish_recent` or `answer_from_index` ends with a cut
code (0 none, 1 matches, 2 recent). The empty-term pick returns the full
input order. In the answer composition the empty-term pick would be that
identity, and an indexed search would finish with identity order keys.
Both implementations skip those no-ops. `finish_search` returns only
indices, so its caller retains the candidate cut. Listing metadata and
filesystem access stay with the host.

Rust and Pruv use UTF-8 strings. JS strings with lone UTF-16 surrogates
and matches that consist of half a surrogate pair are outside the port.
The host mtime conversion models finite values.

## Running

Run from this directory with Python 3, Rust, and Node with
`node:module.stripTypeScriptTypes`. The LLVM lane also uses Clang.
Set `PRUVC_RS` to an existing compiler or build `pruvc-rs` in the repo with
`cargo build --release`. The default source is read with `git show` from
`/Users/spica4345/Projects/lair`. Use `--lair-copy DIR` on any command to
supply the pinned file at `DIR/src/backend/workspace-files.ts`.

```sh
python3 run.py --hand-only --only cases
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only perf --rounds 3 --calls 3
```

`--backend rust|llvm|both` selects a verified lane. The mutation suite
changes equivalent hand and Pruv sites for rank ties, name priority,
timestamp direction and BOM whitespace. The timing cells use 1,000 and
20,000 files for the two-term pick and 20,000 for recent. They print
median per-call times and the Pruv/hand ratio.

## Contracts and compiler gaps

The contracts cover result index bounds, exact search and recent lengths,
cut values and their boundary lengths, and the empty-query pick identity.
The internal pick contract caps results with parsed terms at 201 slots,
including the cut. The public pick allows the uncapped identity result
for a query without terms.

- **LMAPJR-V1** applies to indirect stable sort order. Sortedness, tie
  order and permutation are checked by the judge. Exact membership,
  term splitting and normalization agreement with JS also rely on the
  judge. The proof pins the pick identity for an empty string, while
  the judge checks the identity for nonempty whitespace-only queries.
- With search terms, the pick contracts give no lower bound on the result
  length (membership is not proven), so a plan that selects nothing would
  also satisfy them. The judge and mutants cover selection.
- **LMAPGF-P1 / LMAPIZ-P1** cover generated entry scans of `Vec<String>`.
  **LMAPEK-P1** covers the related string representation checks.
- **LMAPHS-G1** applies to substring search. Both ports use byte loops
  with native `u8` and `usize` in hand Rust.
- **LMAPFM-P1** covers reserve lowering. The Pruv port uses local
  new-plus-reserve where hand Rust uses `Vec::with_capacity`.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 9.7-10.3 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick-M (1000 files) | 0.840 (0.820-0.860) | at or under hand |
| rs/rust | pick-L (20000 files) | 0.820 (0.820-0.830) | at or under hand |
| rs/rust | recent-L (20000 files) | 0.770 (0.730-0.780) | at or under hand |
| rs/llvm | pick-M (1000 files) | 0.800 (0.790-0.810) | at or under hand |
| rs/llvm | pick-L (20000 files) | 0.770 (0.710-0.770) | at or under hand |
| rs/llvm | recent-L (20000 files) | 0.820 (0.790-0.820) | at or under hand |
