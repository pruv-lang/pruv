# LMAP-HI · File library decisions

`root.pruv` and `hand/filetarget.rs` implement the decision routines from Lair
`6e7cbdaa`, `src/renderer/file-library.ts:270–355`: `sessionHasFiles`,
`itemKey`, `brokenText`, `originText`, `previewContext`, `fileTarget`, and
`wantsThumb`. The host inputs follow `SessionFileItem` in
`src/shared/contracts.ts`. `file_ext`, `file_kind`, and their private
dependencies are copied unchanged from [filetypes](../filetypes/README.md),
which ports `src/shared/file-types.ts`.

`run.py` stages the pinned sources in a temporary directory. `judge.mjs`
checks each source line before executing the decision fragments and uses
`harness.rs` output to reconstruct and compare the full values. Translations,
`sourceBoth`, object construction, `steerJump` storage, thumbnail caching and
loading, and DOM work stay on the host. The copied classifiers expose length
facts in their contracts. The `wants_thumb` contract checks eligibility and the
judge checks the exact classifier decision.

From this directory:

```sh
python3 run.py --only cases --hand-only
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only perf --rounds 11
```

Cases and perf use the existing compiler via `PRUVC_RS` (or its default
release path) on rs/rust and rs/llvm. Mutants use rs/rust and must fail
verification or disagree with the oracle. Pass `--lair-copy DIR` to read the
two pinned source files from a tree in place of the local Lair Git checkout.
Perf alternates hand and Pruv order and prints median Pruv/hand ratios for
item_key M (100,000 fallback calls) and has_files L (100,000 all-zero turns).

| ID | Pinned Lair | Port spec |
| --- | --- | --- |
| KD-1 | Inherited extension keys such as `constructor` and `__proto__` resolve on the kind table. | Kind lookup uses only its explicit entries. |
| KD-2 | Unicode lowercasing maps U+212A to `k`, so `x.MKV` qualifies for a thumbnail. | The copied classifier lowercases ASCII only. |

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 0.9-1.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | item_key M: median | 1.045 (1.031-1.095) | over hand in every run |
| rs/rust | has_files L: median | 0.750 (0.750-0.751) | at or under hand |
| rs/llvm | item_key M: median | 0.913 (0.897-0.946) | at or under hand |
| rs/llvm | has_files L: median | 0.750 (0.750-0.751) | at or under hand |
