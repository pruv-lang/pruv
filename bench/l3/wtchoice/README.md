# Worktree choice port

The oracle is Lair's `src/renderer/worktree-ui.ts` at commit `8bd72631`
(`8bd726318597f67d989e4899e36a423cdec03a51`). The judge checks lines
40–195 against one SHA-256 digest per line before executing the selected
TypeScript declarations in a VM with host stubs. The digests keep the pin
exact without copying the source comments into this bundle.

| Entry | Lair lines | Codes and projection |
|---|---:|---|
| `chat_folder_root` | 46–50 | Empty root represents absence |
| `place_for` | 61–65 | 0 absent, 1 here |
| `known_folder` | 70, 81–90 | Memo 0 absent, 1 loading, 2 done. State 0 loading, 1 none, 2 ready. Lookup records a request |
| `folder_kind` | 93–99 | Kind 0 git, 1 plain, 2 none, 3 loading |
| `git_folder`, `plain_folder` | 102, 105 | Predicates over the kind code |
| `folder_name` | 108 | Half-open UTF-8 byte range |
| `current_branch_source` | 111–115 | 0 branch, 1 commit, 2 empty fallback |
| `place_choice` | 118–123 | Saved 0 other/absent, 1 worktree, 2 copy. Output 0 folder, 1 worktree, 2 copy |
| `base_stale`, `base_fresh` | 134, 153–164 | Request and cache-hit decisions, respectively |
| `base_choice_op` | 167–170 | 0 delete, 1 set |
| `isolation_for` | 185–191 | Kind 0 absent, 1 copy, 2 worktree. Flag controls sending the base |

The host supplies snapshot, cache, selection, clock and prior decision inputs
and performs their effects. The oracle exercises the original composed
functions. The port entries implement their projected decisions independently.
An absent base cache entry has no loading flag. The judge supplies only that
representable combination for an absent entry. Ages are exact integer milliseconds
within JavaScript's exact integer range.

## Run

Run from the repo root with Python 3, Node 22.13+ with
`node:module.stripTypeScriptTypes`, Rust, and Clang for the LLVM link. Use a
Pruv Rust compiler for the checkout, or select one with `PRUVC_RS`.
`PRUV_CLANG` selects Clang when the default installation cannot link LLVM output.

```sh
python3 bench/l3/wtchoice/run.py --lair-copy /path/to/pinned-lair --rounds 7
```

Both `rs/rust` and `rs/llvm` run by default. Select a phase with
`--only cases`, `--only mutants`, or `--only perf`. The deterministic randomized
cases accept `--seed` and `--random`. The default case source is the pinned Git
object in the local Lair checkout. Perf needs no Lair source.

For the PC Linux lane, prepare a temporary copy of the pinned source before
invoking the lane. Keep the copy untracked and remove it after running.

```sh
d=bench/l3/wtchoice/_lair
mkdir -p "$d/src/renderer"
git -C /Users/spica4345/Projects/lair show 8bd72631:src/renderer/worktree-ui.ts > "$d/src/renderer/worktree-ui.ts"
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- \
  'python3 bench/l3/wtchoice/run.py --lair-copy bench/l3/wtchoice/_lair --rounds 7'
```

Perf reports median Pruv time divided by median hand Rust time, with alternating
sample order each round. The four smoke cells use a long path with an 8192-byte
name, tiny kind and choice inputs, and mixed memo and freshness inputs.

## Source notes and proof scope

- The comment above `currentBranch` says seven characters. The code returns the
  entire commit. A present empty branch wins over the commit. The judge checks both.
- The ports use the same branches, input borrows, result records, and allocation-free
  bodies. The name scan walks backward over `u8` with `usize` positions on both
  sides (LMAPKG-S1, LMAPHE-S1). Only the Pruv proof terms cast indices to
  `i64` for quantified ranges and termination.
- Pruv spells Rust's string equality as `string_eq` (SPEC R-6-2c,
  GAPS LMAPBZ-C1 closed). It carries the same input and equality semantics.
- The postconditions pin the complete projected results, including readiness and
  refresh precedence, the 10000 ms boundaries, and the exact last segment or
  whole-path fallback. The name proof checks bounds, nonemptiness, UTF-8 boundaries,
  the separator before a nonzero start, and the separator-only suffix. It proves
  the result has no separators unless the entire path is separators. There is
  no projected result gap under LMAPKF-C1. The VM checks the TypeScript-to-entry
  projection and relevant host observations. Pruv verifies the entry contracts.
- The five mutants change refresh timing, worktree exclusion, backslash handling,
  commit fallback, and base-list membership. Only a proof failure or a judge
  mismatch counts as a kill.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 4.3-5.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | folder_name L | 0.993 (0.963-1.002) | noise band (under median) |
| rs/rust | folder_kind tiny | 1.337 (1.212-1.441) | over hand in every run |
| rs/rust | place_choice tiny | 0.987 (0.965-1.068) | noise band (under median) |
| rs/rust | known_folder M | 0.969 (0.910-1.055) | noise band (under median) |
| rs/llvm | folder_name L | 0.932 (0.925-0.942) | at or under hand |
| rs/llvm | folder_kind tiny | 1.257 (1.235-1.268) | over hand in every run |
| rs/llvm | place_choice tiny | 1.136 (1.094-1.197) | over hand in every run |
| rs/llvm | known_folder M | 1.113 (1.033-1.139) | over hand in every run |
