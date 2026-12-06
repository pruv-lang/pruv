# LMAP-QW · phone Git view

Ports two decisions from Lair `5f14b25b:src/remote/phone-git.ts`. `last_segment` skips trailing `/` and `\` and borrows the last path segment. `other_worktree_hidden` checks the exact refusal key and a non-empty directory on host-read strings; on a match the host takes the exposed name from the same `last_segment`.

Hand Rust walks bytes as `u8` and positions as `usize`. Both implementations make two backward passes and allocate nothing. The 1 MiB path bound is the bench contract.

The judge compares the path names and the refusal verdict obtained from `branchesOf` and `otherWorktreeHidden`. `RANGES` in `run.py` and `source-lines.json` check each original source line. `isWireText` is taken from the same commit. There are no known output differences. WireText handling, message substitution, scrub, JSON field projection and async requests stay on the host. The projections reviewed have no extra ordering or count caps.

```sh
python3 bench/l3/phoneview/run.py --stage-lair bench/l3/phoneview/.lair
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/phoneview/run.py --lair-copy bench/l3/phoneview/.lair'
```

The Linux smoke measures `last_segment` M and `other_worktree_hidden` tiny. `branch_rows` L is excluded on both backends because the full row conversion is host JSON transport work. Cases and mutants need Node 22.13 or newer. `PRUVC_RS` selects an existing compiler. For a separate `--lair-copy DIR`, place the pinned-commit `src/remote/phone-git.ts` and `src/shared/i18n/wire.ts` under `DIR` at their original paths. The staging folder `.lair` is not committed.
