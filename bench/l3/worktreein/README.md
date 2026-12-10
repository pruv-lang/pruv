# worktreein: worktree / branch / copy request input shape checks

Ports the 9 readers of `WORKTREES_INPUTS` and their schemas (src/backend/inputs/worktrees.ts) at Lair commit
`dc75b4738`, with the checks they use from src/backend/inputs/common.ts (`FILE_PATH_MAX`, `fits`, `idSchema`,
`sha256Schema`, `filePathSchema`, `noNulTextSchema`), src/backend/requests/common.ts (`identifier`) and
src/shared/input-limits.ts (`PATH_MAX`).

## Shapes

- `action_of -> Option<Action>` and `method_of -> Option<MergeMethod>` turn the raw text into enums.
- Each reader has its own result; `None` / `false` means the Lair reader returns `undefined`:
  `worktree_status`, `worktree_merge_view`, `copy_view` -> bool; `worktree_prep_view -> Option<PrepView>`;
  `worktree_prep -> Option<PrepRead>`; `worktree_merge -> Option<MergeRead>` (the payload says whether to keep
  `planStepToken`); `copy_change -> Option<CopyRead>`; `branch_view -> Option<BranchView>` (`CompareFiles` says whether
  to keep `turnId`); `branch_change -> Option<BranchChange>` (`Rename` says whether to keep `from`).
- `command`, `message`, `name`, `planStepToken` are `Option<String>` (`None` = absent or not a string); `turnId` and
  `from` are `TextField { Absent, Text, Other }`; `discard` and `deleteBranch` are `Option<bool>` (`None` = not a
  boolean).
- Required id / path / hash / head fields and `action` / `method` are `str`; the host passes "" for a non-string, and ""
  fails every check on them.

## Files

- `hand/worktreein.rs` and `root.pruv`: the same types and fns in the same order. Bytes are `u8`, lengths and positions
  `usize`. Byte predicates and the UTF-16 width walk follow bench/l3/delegatein and viewinput.
- `judge.mjs`: cuts the pinned Lair lines out of the copy by number, checks each range by sha256 (`RANGES` in run.py),
  runs the readers with a small Valibot stand-in and compares the whole returned object. No Lair text is stored here. No
  known differences. A lone surrogate becomes U+FFFD over the UTF-8 wire; the UTF-16 length and verdict are the same.
- `harness.rs`: the only place with packets; it maps the result enums back to a number and three keep flags. It counts
  allocations and peak heap.
- `run.py`: structure check, generated and fixed cases, 13 mutants, alternating hand / Pruv perf cells with max RSS.

## Run

From the repo root (`PRUVC_RS` may point at a built compiler):

```sh
python3 bench/l3/worktreein/run.py                      # structure, cases, mutants, perf
python3 bench/l3/worktreein/run.py --only structure|cases|mutants|perf [--hand-only]
```

The pinned sources are read with `git -C $LAIR_REPO show` (default `~/Projects/lair`). Without a usable checkout pass
`--lair-copy <folder holding the four src/... files at dc75b4738>`
(work/gapfix14c7/prep_lair_copy.py makes one).

## Contract gap

Contracts pin the scalar results and one postcondition per result variant; length-limit contracts prove the ASCII
boundary and acceptance of non-ASCII text whose UTF-8 byte length is within the limit. The exact UTF-16 boundary for
non-ASCII text over the byte limit is checked by the judge cases (LMAPKF-C1 family). Postconditions over the text inside
`Option<String>` / `TextField` spell the byte ranges out, because `u8(..)` on those bytes is not provably in range.

## Results (2026-12-11, base main 18b3f8bd)

- Cases (Mac): 5034 (1842 generated + 3192 fixed) on hand, rs/rust and rs/llvm, 0 unexplained differences.
  Before the re-shape: 1842 cases, 0 unexplained, mutants 9/9.
- Mutants: 13/13 killed (12 by the verifier, "count astral as one unit" by 30 cases).
- Structure vs hand: 0 differences (9 types, 39 fns).
- Perf smoke (PC Linux, 9 alternating rounds, median Pruv / hand time; every cell 0 allocations, 0 peak heap on both,
  max RSS 1.00x):

| cell | rs/rust | rs/llvm |
|---|---|---|
| command_ok L | 1.001x | 0.990x |
| path_ok L | 1.001x | 1.008x |
| branch_view M | 1.123x | 0.995x |
| worktree_status tiny | 0.889x | 0.909x |
| worktree_merge M | 0.894x | 0.995x |
