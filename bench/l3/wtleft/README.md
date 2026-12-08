# wtleft (LMAP-UQ): worktree leftovers: dir name, porcelain list, branch lines, name checks, notice texts, log tail, port pick

Port of the pure leftovers of Lair `src/backend/worktrees.ts` at commit `b5bfc4fc3`: `worktreeDirName` (the 20-unit cut and the
id strip / 8-unit cut), the `listGitWorktrees` porcelain parse, `checkBranchName` pre-checks (trim, 200 UTF-16 units / NUL, `-`,
`@{`, the `check-ref-format` result compare), the `listBranches` line parse, `copyNotice` / `copyNoticeWire`,
`worktreeNoticeWire` / `worktreeNotice` (key pick, base name, `firstLine`), `startStateNote`, the `prepareNotes` note picks
(include copied / existing / skipped / detail, failed, setup), `worktreeEnv`, the `readSetupLog` line tail and the
`allocatePort` group pick.
Not ported (host): git runs, `check-ref-format`, fs, the `portFree` probes, `startSetup`, `wire` / `wireKo` / `wireEn`, the class
record store and Promises, `basename`, `realFolderName` (wsfolder; the judge uses an identity), the async parts of `prepareNotes`.
`firstLine` is a file-local const of this Lair file (no port of it in wtpreview; githist's `first_line` is another const).

- `hand/wtleft.rs`: hand Rust first (`u8` / `usize` walks). `root.pruv`: same fns, same order (42 fns, 22 pub), verified on rs/rust
  and rs/llvm. `harness.rs`: lane trait (hand / Pruv), cases and perf. `judge.mjs`: runs the exact Lair lines (19 pieces, 104
  lines, each a run of consecutive lines; `run.py` checks it; `assemble.py` builds the judge tree).
- Entries (Rust shape): `cut_name`, `dir_name`, `parse_worktrees -> Vec<Listed>`, `branch_name_err -> Option<NameErr>`,
  `check_rejects`, `name_arg`, `parse_branches(out, head: Option<String>, used: Vec<Used>) -> Vec<Branch>`, `group_digits`,
  `copy_wire`, `copy_notice(name, Option<CopyCounts>)`, `start_note`, `include_key`, `include_note`, `failed_note`, `setup_note`,
  `first_line`, `base_name`, `notice_key -> NoticeKey`, `notice`, `env_port`, `tail_lines`, `port_pick(claims, used, free)`.
- Redesigns: UTF-16 `.length` / `.slice` are counted from UTF-8 bytes; the `Result<&str, NameErr>` check is `Option<NameErr>`
  plus the host taking the trimmed text; `CopyCounts` fields are `i64` (`Option<{usize, usize}>` params are rs/llvm
  small_int_unsupported on this base, GAPFIX-12 is not merged here); `portFree` answers arrive as `Vec<bool>` per group.
- Known difference KD-1: a JS slice can leave a lone high surrogate at a cut; hand and Pruv drop the whole char (the judge strips
  it and counts it).

## Run

```
PRUVC_RS=<release pruvc> python3 bench/l3/wtleft/run.py
python3 bench/l3/wtleft/run.py --only cases|mutants|structure|perf [--random N] [--lair-copy DIR]
```
`--lair-copy DIR` holds `src/backend/worktrees.ts` at `b5bfc4fc3` (untracked).

## Result

- cases (Mac, default size, seed 1): 67371 on rs/rust and rs/llvm, 0 unexplained differences (hand and Pruv both equal the Lair
  lines; KD-1 stripped 789 times). Kinds: A 9332, B 7880, C 1155, D 3432, F 330, G 28, K 14556, N 12408, P 3013, Q 360, S 70,
  T 11283, V 9, W 3340, X 175.
- mutants: 40/40 killed (Mac). Structure: 42 fns, 22 pub, diff vs hand = 0.

## Perf smoke (PC Linux WSL, 9 alternating rounds, medians; ratio = Pruv / hand)

| cell | calls | rs/rust | rs/llvm | allocs Pruv/hand (rust / llvm) |
|---|---|---|---|---|
| branches_M (2000 refs) | 2000 | 0.952 | 1.037 | 8044000 both / 8044000 both |
| branches_L (20000 refs) | 200 | 0.944 | 1.008 | 8005000 both / 8005000 both |
| worktrees_M (200 worktrees) | 20000 | 1.042 | 0.999 | 11560000 both / 11560000 both |
| tail_M (128 KB log) | 2000 | 0.993 | 1.000 | 2000 both |
| notices_M (4 texts / call) | 200000 | 0.872 | 0.755 | 4073333 / 4966666 (both back ends) |
| names_M (tiny) | 200000 | 0.962 | 0.882 | 0 |
| port_M (tiny, 800 claims) | 20000 | 0.983 | 0.976 | 60000 both |

Peak heap equals hand except rs/llvm branches_M 520881/447153, branches_L 4177617/3731744, worktrees_M 44656/38512
(record Vec growth). Cells over 1.0x are in GAPS row LMAPUQ-P1; the entry-shape gaps are LMAPUQ-G1.
