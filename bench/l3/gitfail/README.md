# LMAP-UH — git failure text, chunks, EOL and quick repo checks (Lair `src/backend/git-changes.ts`)

Lair commit `18e452470`. The pure parts of `git-changes.ts`: the commit / push failure classifiers (`commitFailure`,
`pushFailure`, `remoteFailureCode`, `gitFailure`), `gitProblem`, `chunked` / `chunkedPaths`, `decode` (EOL verdict),
`encodeLike`, the line count of `countOne`, `splitFields`, the `readRepo` quick path, the `target` path checks and the
`glance` branch line. Everything else in the file (the `runGit` / `findGit` plumbing, fs, sha256, the class, `lastFetches`) stays
on the host.

## Entries (`hand/gitfail.rs`, `root.pruv`, same 14 functions in the same order)

`commit_failure`, `push_failure`, `remote_failure_code`, `git_failure`, `git_problem`, `chunked`, `chunked_paths`,
`decode_eol`, `encode_like`, `text_lines`, `split_fields`, `quick_repo`, `target_path`, `glance_branch`. Failure results are
enums (`CommitWhy`, `PushWhy`, `Code`) plus the output text; the Korean reasons and wire keys are fixed per variant and mapped
by the host. `git_problem` returns a `Problem` instead of throwing `WireError`.

Copied unchanged (not re-ported, excluded from the structure diff): the `strip_user_info` block from `bench/l3/gitremote` and
the JS `trim` helpers from `bench/l3/ccsettings` (Pruv side: `pub` dropped).

Hand Rust walks `u8` / `usize` where Lair walks bytes or UTF-16 units, never widened to `i64` (LMAPHE-S1). Entry `requires`
stay on the judged range; there is no per-element `forall` on any entry.

Shape differences at the harness boundary (GAPFIX-11 is not on this base):

* `chunked` / `chunked_paths`: hand returns borrowed parts, Pruv returns part ends (`Vec<usize>`, LMAPAI-G1); the harness cuts.
* `split_fields`: hand `Vec<&str>`, Pruv field ends (`Vec<usize>`, LMAPUH-S1); the harness cuts.
* `encode_like`: hand `Vec<u8>`, Pruv `Encoded { bom, body }` (P11); the harness prepends the BOM.

## Not ported (host)

`runGit`, `findGit`, `execFile`, fs reads / `lstat` / `realpath`, `path.join` / `relative`, sha256, `lastFetches`, the
`GitChanges` class and the Korean / wire text tables.

## Known differences

* KD-1 — UTF-16 `slice(0, 300)` / `slice(-2000)` cuts are counted from UTF-8 lead bytes; the judge works on JS strings.
* KD-2 — a cut that would split a surrogate pair drops the half (Lair keeps a lone surrogate, which is not valid UTF-8). The
  judge treats a lone surrogate at the cut as dropped.

Gaps cited: LMAPAI-G1, LMAPGI-G1, LMAPUC-P2, P11, PERFDEBT2-U1, LMAPIW-P1. New: GAPS LMAPUH-P1, LMAPUH-P2, LMAPUH-S1.

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/backend/git-changes.ts` at the pin; never committed). The judge runs the exact Lair lines in Node.

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9] [--random 3000] [--seed N]
MUTANTS_ONLY=name1,name2 python3 run.py --only mutants
```

Smoke cells: `commit` / `push` / `remote` M (2000) / L (20000 bytes of output), `git_failure_M`, `chunked_paths` M (20000
paths) / L (200000), `decode_eol` M (1 MB) / L (16 MB), `split_fields_M` (20000 lines), `git_problem_tiny`; allocation count
and peak heap come from the counting allocator in `harness.rs`.
