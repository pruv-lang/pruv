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
