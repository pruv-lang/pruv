# ViewGate

An allocation-free port of the pure view-only and host-feature decisions of
Lair commit `dc75b4738`: `src/renderer/view-only.ts`,
`src/renderer/host-features.ts` and the `GUEST_FEATURE_HOST_ADMIN` constant at
`src/remote/shared.ts:267`.

- `root.pruv` and `hand/viewgate.rs` have the same types and the same
  functions in the same order, with the same loops, branches and comparisons
  (`python3 run.py --only structure`).
- `harness.rs` drives both ports with identical rows and measures time,
  allocations and peak heap. Text packets exist only there.
- `run.py` cuts the 14 judged ranges (47 lines) by line number, asserts each
  line count and sha256, and hands them to `judge.mjs`, which strips the types
  with Node and runs them with injected connection, snapshot and feature-list
  state. No Lair source is committed here.

## Types

The enums follow Lair types that are cited, not judged (all in
`src/remote/shared.ts` at the pin).

| port | Lair | meaning |
|---|---|---|
| `Permission { Full, ViewOnly }` | `DevicePermission` (:296) | `None` is null or empty |
| `Phase` (six variants) | `RemotePhase` (:846) | same order |
| `Gate { permission, phase }` | `GuestGate` | `Option<Gate>`: `None` is no connection |
| `Block { Revoked, Checking, Disconnected, ViewOnly }` | the reason of `guestBlockReason` | `None` is open |
| `Role { Editor, Viewer }` | `ParticipantRole` (:302) | `None` is no access |
| `Access { project_id, role }` | `ParticipantAccess` (:304) | the first entry of a project wins |
| `Project { id, path }` | the `projects` argument of `folderEditable` | the first path match wins |

`known: Option<Vec<String>>` is Lair's `string[] | null` feature list. `remote`,
`local`, `web` and `snapshot` are host facts and stay bools.

## Narrowings and workarounds

- `guestBlockReason`'s `input` only picks between two text keys of the same
  reason. The port returns the reason; the key pick stays host text. The judge
  asserts that Lair's key matches `input` and compares the reason.
- The participant is `has_participant: bool` plus `access: Vec<Access>` (empty
  when absent). An `Option<record holding a Vec>` entry parameter is not
  accepted on this base (LMAPPLAN177-G1 / 178-G1, GAPFIX-30).
- An absent project id is the empty string, which Lair treats the same way
  (`!projectId`).
- The port handles well-formed UTF-8. Lone UTF-16 surrogates are out of scope,
  and so are window, IPC, listeners, refresh and translation.
- `participant_role`'s contract states when the result is `Editor` and when it
  is `Viewer`. A third clause (`result == Some(access[i].role)` for the first
  match `i`) made the solver give up on `project_editable`, so it is not there.

## Run

```sh
python3 run.py                         # structure, cases, mutants
python3 run.py --only mutants --no-verify
python3 run.py --only structure
python3 run.py --only perf --bench 9
python3 run.py --lair-copy /path/to/pinned-files
```

`--lair-copy` reads the three pinned files from a directory with the same paths
(`python3 work/gapfix14c7/prep_lair_copy.py bench/l3/viewgate` makes one).
Otherwise they are read from `~/Projects/lair` or `LAIR_REPO` with `git show`.
Set `PRUVC_RS` to reuse a compiler build and `CLANG` to select a Clang matching
the emitted LLVM IR. `--backend rust` or `--backend llvm` selects one back end.

## Results (2026-12-11, on main 2b607d59)

- Cases: 41955 per lane (41400 generated, as before, plus 555 fixed), 0
  differences on hand, rs/rust and rs/llvm.
- Mutants: 10 of 10 killed on both back ends: 8 rejected by the verifier, and
  `viewer_edits` and `connected_ignored` (solver gives up) caught by the cases.
  With `--no-verify` the cases catch all 10.
- Structure difference: 0 (14 functions, 7 types).

## Smoke performance (2026-12-11, PC Linux, main 2b607d59 + the re-port)

Time is the median per-round ratio Pruv / hand. Run A: 9 alternating rounds,
load 10-15. Run B: 15 rounds, load 23-28. Neither lane was quiet.

| back end, cell | time A | time B | allocs (Pruv / hand) | GAPS |
| --- | ---: | ---: | --- | --- |
| rs/rust participant_role-M | 0.950 | 0.960 | 0 / 0 | LMAPABW-P5 (RSS 1.001x) |
| rs/rust participant_role-L | 1.015 | 1.019 | 0 / 0 | LMAPABW-P1 |
| rs/rust folder_editable-M | 1.199 | 1.591 | 0 / 0 | LMAPABW-P2 |
| rs/rust host_supports-M | 0.960 | 1.081 | 0 / 0 | LMAPABW-P3 |
| rs/rust block_reason-tiny | 0.922 | 1.030 | 0 / 0 | LMAPABW-P4 |
| rs/llvm participant_role-M | 1.148 | 1.129 | 0 / 0 | LMAPABW-P6 |
| rs/llvm participant_role-L | 1.270 | 1.031 | 0 / 0 | LMAPABW-P7 |
| rs/llvm folder_editable-M | 1.030 | 1.489 | 0 / 0 | LMAPABW-P8 |
| rs/llvm host_supports-M | 3.143 | 5.091 | 1 / 0 (3072 B) | LMAPABW-P9 |
| rs/llvm block_reason-tiny | 1.103 | 0.991 | 0 / 0 | LMAPABW-P10 |

- rs/llvm `host_supports`: the binding for `&Option<Vec<String>>` collects a new
  view vector (128 x 24 B) on every call; there is no host view for this shape.
- rs/rust `folder_editable`: the emitted public entry checks the length of every
  string in both vectors before the body, which stops at the first match.

## Perf history (PC Linux, REMEAS-7, K=5, previous i64-code port)

Measured 2026-12-06 on main 24a2956d with 15 rounds. Ratio = Pruv / hand,
median (min-max).

| back end | cell | ratio |
|---|---|---|
| rs/rust | participant_role-M | 1.135 (1.132-1.174) |
| rs/rust | participant_role-L | 1.126 (1.124-1.133) |
| rs/rust | folder_editable-M | 0.995 (0.988-0.995) |
| rs/rust | host_supports-M | 1.006 (0.996-1.017) |
| rs/rust | block_reason-tiny | 1.000 (0.884-1.123) |
| rs/llvm | participant_role-M | 0.760 (0.751-0.773) |
| rs/llvm | participant_role-L | 0.738 (0.736-0.741) |
| rs/llvm | folder_editable-M | 1.007 (1.000-1.009) |
| rs/llvm | host_supports-M | 0.973 (0.966-0.983) |
| rs/llvm | block_reason-tiny | 1.935 (1.838-2.051) |
