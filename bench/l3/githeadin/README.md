# githeadin

Port of Lair `b7af0679` `src/backend/folder-status.ts` lines 1-80: git-directory walk decisions, `.git` file parsing, HEAD parsing and the write-target key choice. The Node judge checks the pinned source lines one by one, then runs only the needed function bodies and regexes. File contents, stat results, realpath results and git command answers are supplied as input facts. Path operations use Node `path.posix` and `path.win32`. `GIT_ENV_DROP`, IO, `ignoredByTop` and the cache stay on the host.

```sh
python3 bench/l3/githeadin/run.py --only cases --hand-only
python3 bench/l3/githeadin/run.py --only cases --lair-copy /path/to/lair-tree
python3 bench/l3/githeadin/run.py --only mutants
python3 bench/l3/githeadin/run.py --only perf --rounds 5
```

`--lair-copy` takes a tree holding `src/backend/folder-status.ts` at the pinned commit; without it the file is read with `git show` from the local Lair checkout. `--seed` / `--random` control generated cases. Default Pruv checks use rs/rust and rs/llvm. Positions and lengths are `usize` in both the hand Rust and the Pruv port (LMAPKG-S1: an `i64` first version measured 1.97x on `gitfile_line` L, the `usize` version measures about 1.0x).

Results (PC Linux): 3,705 cases, 0 unexplained on hand-only, rs/rust and rs/llvm. 7/7 mutants killed (3 by cases, 4 by the verifier). Perf is smoke only, Pruv/hand: head_status L 0.92x (rs/rust) / 0.99x (rs/llvm), gitfile_line L 1.00x / 1.01x, key_choice tiny 1.00x / 1.01x.

| Row | Scope |
| --- | --- |
| LMAPKF-C1 | Constants, walk branches and key choice are pinned by contracts. The `.git`-file span, the HEAD result, the first regex capture, the worktree suffix, Windows absolute-path detection, full path normalization and the 255/1024 UTF-16 boundaries are judged by execution only; a contract does not rule out an implementation that always fails or returns empty on part of these inputs. |
| KD-1 | Windows normalization covers local absolute paths and plain drive roots. UNC, device namespaces and drive-relative paths (`C:foo`) are excluded. A POSIX base directory is absolute. |
| KD-2 | If UTF-16 unit 1024 of HEAD is the first half of a surrogate pair, Rust/Pruv drop the whole character. JS keeps a lone surrogate that has no UTF-8 byte range, so those inputs are excluded from comparison. |
| LMAPMG-S1 | `walk_step`, `key_choice` and the `Span`/`Head` helper results are `i64` in Pruv and `usize` in hand for the small helpers (`walk_step`, `key_choice`, `max_depth`, `gitfile_cap`, `is_worktree_gitdir`, `resolve_join` positions). Their cells are tiny or unmeasured. Owed to REMEAS-n. |
