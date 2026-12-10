# Sync owner home pick and owner stamps

A port of the pure decisions of Lair `src/backend/sync-owner.ts` at commit
`dc75b4738`: the home project pick of `transferSyncOwner` (lines 19-36) and the
per-session stamp decision of `stampSyncOwners` (lines 48-59).

- `root.pruv` and `hand/syncowner.rs` have the same types and the same functions
  in the same order, with the same loops, branches and comparisons
  (`python3 run.py --only structure`). The one spelling difference: Pruv names
  the payload `Device(name_same: bool)`, the hand writes `Device(bool)`.
- `harness.rs` drives both ports with identical rows and measures time,
  allocations and peak heap. Text packets exist only there.
- `run.py` cuts the two judged ranges (30 lines) by line number, asserts each
  line count and sha256, and hands them to `judge.mjs`, which strips the types
  with Node and runs them with a fake `within` and fake deps. No Lair source is
  committed here.

Host (not ported): `within(project.path, target)`, the session iteration, the
owner / previous / name string compares, spreading and `delete` of the session
and sync objects, `saveHead`, `forgetPlan`, `changed`.

## Types

| port | meaning |
| --- | --- |
| `Candidate { path_len, within }` | one registered project: its path length in UTF-16 units and whether it contains the target |
| `home_pick(Vec<Candidate>) -> Option<usize>` | the longest containing project, the first of equal lengths; `None` when none contains it |
| `Owner { Unsynced, Device(name_same), Previous, Other }` | no `sync` record; owned by this device (with the same or an old name); owned by the previous device number; owned by another device. The host checks this device before `previous`, and an undefined owner equal to an undefined `previous` is `Previous`, as in Lair |
| `stamp(temporary, terminal, owner) -> Stamp` | `Write` saves the owner stamp, `Skip` leaves the session |
| `stamp_batch(Vec<Row { temporary, terminal, owner }>) -> Vec<Stamp>` | the same verdict for every session |

One strict-`>` scan equals `filter(...).sort(by length desc)[0]` because the
sort is stable.

## Known differences (KD)

- KD-1: `within` is the host's; the judge passes a deterministic fake and
  compares on the same results.
- KD-2: path length is UTF-16 units computed by the host (the judge uses
  `path.length`).
- KD-3: "first wins on ties" is judged by Node against the real stable sort
  (LMAPJR-V1); the proof states the strict-less prefix, not stability.

## Run

```sh
python3 run.py                         # structure, cases, mutants
python3 run.py --only mutants --no-verify
python3 run.py --only structure
python3 run.py --only perf --bench 15
python3 run.py --lair-copy /path/to/pinned-files
```

`--lair-copy` reads the pinned file from a directory with the same path
(`python3 work/gapfix14c7/prep_lair_copy.py bench/l3/syncowner` makes one).
Otherwise it is read from `~/Projects/lair` or `LAIR_REPO` with `git show`.
`PRUVC_RS` names the compiler (default: this repository's release `pruvc`),
`CLANG` selects a Clang matching the emitted LLVM IR, `--backend rust` or
`--backend llvm` selects one back end.

## Results (2026-12-11, on main 2b607d59)

- Cases: 1816 per lane (1768 as before plus 48 fixed), 0 differences on hand,
  rs/rust and rs/llvm.
- Mutants: 15 of 15 rejected by the verifier on both back ends; with
  `--no-verify` the cases catch all 15.
- Structure difference: 0 (3 functions, 4 types).

## Smoke performance (2026-12-11, PC Linux, main 2b607d59 + the re-ports)

15 alternating rounds, load 28-31 (not a quiet lane). Time is the median
per-round ratio Pruv / hand.

| back end, cell | time | allocs (Pruv / hand) | peak heap B | GAPS |
| --- | ---: | --- | --- | --- |
| rs/rust home_pick-L | 0.913 | 0 / 0 | 0 / 0 | |
| rs/rust stamp_batch-M | 0.872 | 1 / 1 | 10000 / 10000 | |
| rs/rust stamp-tiny | 1.236 | 0 / 0 | 0 / 0 | LMAPABX-P1 |
| rs/llvm home_pick-L | 2.179 | 0 / 0 | 0 / 0 | LMAPABX-P2 |
| rs/llvm stamp_batch-M | 1.121 | 2 / 1 | 90000 / 10000 | LMAPABX-P3 |
| rs/llvm stamp-tiny | 1.028 | 0 / 0 | 0 / 0 | LMAPABX-P4 |

- rs/llvm `home_pick`: each element is read through the record-Vec host view
  function and the whole `Candidate` is copied out.
- rs/llvm `stamp_batch`: the result comes back with 8-byte enum elements and the
  binding collects it into a second, 1-byte-per-element `Vec<Stamp>`.

## Gaps cited

LMAPJR-V1 (first-max order judged by Node), LMAPYK-G1 / LMAPAAP-C1 (a contract
cannot call the enum-returning `stamp`, so `stamp_batch` writes the property
out), LMAPPLAN176-G1 (`Owner` is passed by value).
