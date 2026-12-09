# LMAP-VQ · ghdraft

Pure port of the PR draft's base branch choice and issue link pick in `src/backend/github.ts` from Lair commit `edf5b7659` (read-only source): `baseCandidates` (978-984), `positive` (1232), `draftIssue` (1293-1301) and `draftExtIssue` (1304-1311), with the `text` callee (420; a host read in LMAP-VN bench/l3/ghprrec, applied here to Option fields). Base: Pruv `026d65a7` (on `3766faac`, after `8e0f8b80`).

## Step 0 · design

- `baseCandidates` is split at the git call. `needs_remote_check(default_branch, wanted_raw)` is the condition `wanted && wanted !== defaultBranch` (with `wanted` the JS-trimmed `worktreeBaseRef`); the host asks `branchOnRemote` only when it holds and passes the answer to `base_candidates(default_branch, wanted_raw, on_remote) -> Bases { base_branches: Vec<String>, default_base: String }`. An absent `worktreeBaseRef` is `""` (K07: no `Option<&str>` entry params; `defaultBranch` is already a plain string, `''` when unknown).
- The trim is a `&str` view (`trimmed`): the JS `String.prototype.trim` set on UTF-8 bytes, copied from bench/l3/actionpick (<- schedpick, LMAP-TG) without its `wide` flag.
- The store reads (`readGithubIssueLink` / `readIssueLink` per session in `issueSessions` order) stay on the host, which passes one record per session with Option fields: `Some` for a `typeof 'string'` text, and for `number` `Some(n)` only for a safe integer (`Number.isInteger`; any integer past 2^53 is not `positive` either way). A missing link is a record with every field `None`.
- `positive` is the range check `1..=2^31-1` on that integer; `text` is `unwrap_or("")` on a field.
- `sameRepo` folds A-Z only (`fold` / `fold_eq` copied from bench/l3/ghprrec, LMAP-VN); KD-1.
- `draftExtIssue`'s `'linear' | 'jira'` union becomes `enum Source { Linear, Jira }` in the result; the input `source` is the host's `Option<String>` and the port decides.
- Same shape in hand Rust and Pruv (Option fields, `&str` views, `usize` positions, the same functions in the same order). Differences from the hand (gap ids in `work/lmapvq/NOTES.md`):
  - none left in the text / source helpers: `text(x: Option<String>)` and `source_of(source: Option<String>)` take a plain read `Option<String>` param, which lowers to `&Option<String>` like the hand (LMAPVQ-G1 re-port).

Entries: `needs_remote_check`, `base_candidates`, `draft_issue`, `draft_ext_issue`.

## Known differences (KD)

- KD-1: `sameRepo` compares with an ASCII fold; JS `toLowerCase` folds all of Unicode (`É`/`é`, `İ`, the Kelvin sign, `ß`). The judge answers cases with non-ASCII host / repo text by the same lines with each `.toLowerCase()` of the `sameRepo` line folding A-Z only.
- Host work, not ported: `branchOnRemote` (git), the store reads and `issueSessions`, the `typeof` / `Number.isInteger` reads, the `folder` argument.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `github.ts` at `edf5b7659` (420, 978-984, 1232, 1293-1301, 1304-1311), runs them type-stripped with a `branchOnRemote` stub that records whether it was asked (and answers the case's git result), and prints the wire line (the host's Option-field records) and the answer. Ops: `B` the host flow (asked flag, branches, default), `D` draftIssue, `E` draftExtIssue (`~` undefined). Cases flagged `kd` are answered by the KD-1 spec lines; on every other case JS and the spec must agree. Fixed grids (every branch x padded wanted x git answer over each trim member and near miss, every host x repo pair, every number kind, wrong-typed fields, absent / null sessions, every source x key, first-usable order) plus seeded random cases.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show edf5b7659:<path>`) or `--lair-copy DIR` holding `src/backend/github.ts` at the pinned commit.

```sh
python3 bench/l3/ghdraft/run.py --only cases --seed 1 --random 10000
python3 bench/l3/ghdraft/run.py --only mutants
python3 bench/l3/ghdraft/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.

## Results (PC Linux, linuxrun, `rustc -O`, K=5 x 3 rounds, base `026d65a7`)

Cases: 2501 fixed + 10000 random (seed 1, 4 KD cases where JS and the spec differ), 0 differences on hand / rs/rust / rs/llvm. Mutants: 18 of 18 killed (7 by the verifier, 11 by cases).

| cell | hand ns / allocs / peak B | rs/rust | rs/llvm |
|---|---|---|---|
| draft_issue M (64 links, usable last, 1e6 calls) | 127702262 / 4000000 / 104 | 1.501x | 1.001x |
| draft_ext_issue M (64 links, usable last, 1e6 calls) | 172286806 / 5000000 / 107 | 1.414x | 1.011x |
| base_candidates S (host flow, 1e7 calls) | 864135295 / 32500000 / 132 | 0.926x | 0.930x |
| max RSS B | 2129920 | 1.000x | 1.000x |

Allocations and peak heap equal the hand in every cell. The rs/rust `draft_*` cells pay the entry wrapper's per-call 2^40 length scan over every element's `Option<String>` fields (removing that one generated line brings them to the hand on a Mac check). Rows: `work/lgapplan/GAPS.md` LMAPVQ-*.
