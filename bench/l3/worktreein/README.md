# worktreein: worktree / branch / copy request input shape checks

Ports the 9 readers of `WORKTREES_INPUTS` and their schemas (src/backend/inputs/worktrees.ts) at Lair commit `8bd72631`
(with the byte checks of `noNulTextSchema` / `filePathSchema` / `idSchema` / `sha256Schema` / `PATH_MAX` from
src/backend/inputs/common.ts, src/backend/requests/common.ts and src/shared/input-limits.ts). Pruv base: `2e90513a`.

Verdict codes start at 1 in source branch order; 0 means the reader returns `undefined`. `keep_step`, `keep_turn` and
`keep_from` tell the host whether to copy the optional field into the returned object. The host tells strings and booleans
apart; optional fields use type code 0 absent / 1 string / 2 other.

- `hand/worktreein.rs` and `root.pruv` decide in the same order. `id_ok`, `sha256_ok`, `lower_hex`, `utf16_fits` and their
  helpers are copied from [viewinput](../viewinput/); public scalar helpers got contracts. Hand Rust walks `u8` bytes with
  `usize` indexes (LMAPHE-S1); Pruv `str[i]` is `i64`.
- `judge.mjs` asserts the pinned TypeScript readers and shared schemas line by line, runs them with a small valibot
  stand-in, and compares the whole returned object. No known differences. A lone surrogate becomes U+FFFD over the UTF-8
  wire; both have the same UTF-16 length and character verdict for these rules, and the returned object uses the original text.
- `harness.rs` / `run.py`: boundary + random cases, 9 mutants, alternating hand / Pruv perf cells (`command_ok` L,
  `path_ok` L, `branch_view` verdict mix M, tiny `worktree_status` verdict).

Run from the repo root (`PRUVC_RS` may point at a built compiler):

```sh
python3 bench/l3/worktreein/run.py --lair-copy <folder holding src/... at 8bd72631>
python3 bench/l3/worktreein/run.py --lair-copy <folder> --only cases|mutants|perf [--hand-only]
```

Without `--lair-copy` the pinned commit is read from `/Users/spica4345/Projects/lair` with `git show`.

Contracts pin the scalar results; length-limit contracts prove the ASCII boundary and acceptance of non-ASCII text whose
UTF-8 byte length is within the limit. The exact UTF-16 boundary for non-ASCII text over the byte limit is checked by the
judge cases (contract gap, LMAPKF-C1 family).
