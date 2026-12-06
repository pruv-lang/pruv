# browsetgt (LMAP-DM): browser target pure rules

Port of the pure half of Lair `src/backend/browser-target.ts` at commit `2b94c19e`:
`sentRemotely`, `browserCallExtras` and the pick rules inside `browserTargetOf`.
Not ported (host): `withinPath` and `isNeutralFolder` (fs / path tests); the host computes them and passes flags in.

- `hand/browsetgt.rs`: hand Rust, written first.
- `root.pruv`: the Pruv port, same fns in the same order (9 fns, 7 pub), verified on rs/rust and rs/llvm.
- Entries:
  - `sent_remotely(via, root_via, root_remote_run) -> bool`. `via`: 0 absent, 1 local, 2 remote, 3 ai;
    `root_via` (used only when `via` is 3): 1 local, 2 remote; `root_remote_run`: 1 when the root's `remoteRun === true`.
  - `call_extras(op, candidates_true, port_present, via, root_via, root_remote_run) -> i64`, bit flags
    1 `remote`, 2 `sentFrom`, 4 `port`. `op`: 1 list, 2 board-shot, 0 other. `candidates_true`: 1 when
    `candidates === true`. A `sent_from_present` param is not taken: it is `via != 0`.
  - `pick_worktree(removed, out_of_root, is_copy, within_folder: [i64], dirs: Vec<String>) -> i64`: the index of the
    longest `dir` among views that qualify, first on a tie (Lair's stable sort), or -1.
  - `deepest_project(within: [i64], paths: Vec<String>) -> i64`: the same for projects, or -1.
- Lengths are JS `.length`: UTF-16 units counted from UTF-8 bytes (continuation bytes 0, 4-byte leads 2, else 1).
- Contracts are exact: each bit / the returned index is pinned both ways, and -1 means no entry qualifies, so an
  always-empty result does not verify. Known differences: none (spec = Lair).

## Run

```
PRUVC_RS=<release pruvc> python3 bench/l3/browsetgt/run.py                # structure, cases, mutants, perf
python3 bench/l3/browsetgt/run.py --only cases|mutants|structure|perf
python3 bench/l3/browsetgt/run.py --only cases --lair-copy <dir>         # dir holds src/backend/browser-target.ts at 2b94c19e
```

`judge.mjs` cuts the exact Lair lines (run.py checks each cut is a run of lines of the copy), stubs `withinPath` with
the case's flags in call order and `isNeutralFolder` with false, and prints the Lair answer and the harness line per
case. Perf is a smoke only (M = 1,000 / L = 100,000 entries with mixed ASCII, Hangul and emoji paths, about 10^6
entries per round; extras = 10^6 calls at M).

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 29.1-34.7 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | deep entries=1000 | 0.960 (0.878-1.050) | noise band (under median) |
| rs/rust | extras entries=1000 | 0.891 (0.803-0.973) | at or under hand |
| rs/rust | pick entries=1000 | 0.945 (0.740-1.153) | noise band (under median) |
| rs/rust | deep entries=100000 | 1.027 (0.945-1.120) | noise band (over median) |
| rs/rust | pick entries=100000 | 1.057 (0.950-1.088) | noise band (over median) |
| rs/llvm | deep entries=1000 | 0.966 (0.920-1.719) | noise band (under median) |
| rs/llvm | extras entries=1000 | 1.014 (0.979-1.065) | noise band (over median) |
| rs/llvm | pick entries=1000 | 1.037 (0.989-1.468) | noise band (over median) |
| rs/llvm | deep entries=100000 | 0.902 (0.872-0.942) | at or under hand |
| rs/llvm | pick entries=100000 | 0.967 (0.931-1.034) | noise band (under median) |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 6.2-8.8 at run start (loaded: 2 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | deep entries=1000 | 1.019 (0.992-1.043) | noise band (over median) |
| rs/rust | extras entries=1000 | 0.996 (0.985-1.008) | noise band (under median) |
| rs/rust | pick entries=1000 | 1.000 (0.995-1.086) | noise band (under median) |
| rs/rust | deep entries=100000 | 1.022 (0.998-1.025) | noise band (over median) |
| rs/rust | pick entries=100000 | 0.982 (0.972-1.026) | noise band (under median) |
| rs/llvm | deep entries=1000 | 0.991 (0.986-1.025) | noise band (under median) |
| rs/llvm | extras entries=1000 | 1.081 (1.076-1.085) | over hand in every run |
| rs/llvm | pick entries=1000 | 1.001 (0.964-1.031) | noise band (over median) |
| rs/llvm | deep entries=100000 | 0.999 (0.968-1.007) | noise band (under median) |
| rs/llvm | pick entries=100000 | 1.037 (1.010-1.067) | over hand in every run |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.7-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | deep entries=1000 | 1.018 (0.987-1.021) | noise band (over median) |
| rs/rust | extras entries=1000 | 0.983 (0.980-0.994) | at or under hand |
| rs/rust | pick entries=1000 | 1.004 (0.978-1.036) | noise band (over median) |
| rs/rust | deep entries=100000 | 1.019 (0.951-1.026) | noise band (over median) |
| rs/rust | pick entries=100000 | 0.966 (0.927-0.999) | at or under hand |
| rs/llvm | deep entries=1000 | 0.994 (0.988-1.015) | noise band (under median) |
| rs/llvm | extras entries=1000 | 1.075 (1.070-1.081) | over hand in every run |
| rs/llvm | pick entries=1000 | 1.017 (1.007-1.020) | over hand in every run |
| rs/llvm | deep entries=100000 | 0.998 (0.957-1.045) | noise band (under median) |
| rs/llvm | pick entries=100000 | 1.039 (1.023-1.081) | over hand in every run |
