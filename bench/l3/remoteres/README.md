# remoteres (LMAP-OW, re-shaped by LMAP-ACA): remote result filters

Port of the filter decisions of Lair commit **dc75b4738** `src/backend/remote-result.ts`. No Lair text is kept in this
folder: `run.py` cuts lines 1 and 4-68 of that file and line 466 of `src/shared/contracts.ts` (`ENGINE_IDS`) by number,
checks each range by sha256, and runs the cut code in Node (types stripped; the imports on lines 2-3 are replaced by an
`EngineId` type stub). The keys a hidden selection deletes are read from the cut line 52 and handed to the judge.

| entry | Lair lines | decision |
|---|---|---|
| `strip_sandbox(Sandbox { Absent, Plain, Commands }) -> bool` | 6-19 | Only a sandbox that has a `commands` key is rewritten without it. |
| `phone_engine_keep(bool, bool) -> bool` | 25-28 | An engine is kept when enabled or installing. |
| `row_keep(Vec<bool>) -> Vec<usize>` | 39-43, 55-57 | Indexes (input order) of rows that are not temporary. A resource row is flagged only when its string session id is temporary. |
| `first_request_hidden(bool) -> bool` | 44-45 | With a first request and a temporary session the host sets the link to `null`. |
| `gate(bool, bool) -> Gate { Skip, ListOnly, SelectionOnly, Both }` | 46-54 | Which of the session list and the selected session need filtering. |
| `attention_keep` -> `Vec<usize>` | 55, 58 | Indexes of attention items that do not belong to a hidden session. |
| `temp_only_paths` -> `Vec<usize>` | 60-63 | When the list hides sessions, indexes of temporary session paths missing from the shared path set. |
| `status_keep` -> `Vec<usize>` | 64 | When temp-only paths exist, indexes of the status keys that are not in that set. |

The host owns the `AppRequestResult` and `EngineInfo` objects, the string / truthiness checks, `deps.isTemporary`,
`deps.sessions()`, object copies and key deletion. The shared paths are the workspace, the project, non-empty folder
paths and the paths of kept conversation rows. Enums are passed by value (LMAPPLAN176-G1, in hand and Pruv). The string
sets are built inside each entry as `HashSet<ref str>` (no set in a public signature, R-6e-27).

## Behaviour classification

- Intent: a remote result hides temporary sessions and Codex isolation recovery commands, and shows the shared path
  state and cancellable engine installs.
- Bug: none found, and the port changes no decision.
- Accident: duplicate paths are decided per input position. A missing workspace path puts an empty string in the shared
  set, and an empty folder path is not a shared-path candidate. Paths must match exactly (no normalisation). Object key
  order is the JS enumeration order.

## How to run

Needs Node with TypeScript type stripping, the Pruv Rust compiler and LLVM tools. The Lair repository is `$LAIR_REPO`
(default `~/Projects/lair`). Without it pass `--lair-copy DIR`, where `DIR` holds `src/backend/remote-result.ts` and
`src/shared/contracts.ts` of `dc75b4738` (`work/gapfix14c7/prep_lair_copy.py bench/l3/remoteres` makes one).

```sh
python3 bench/l3/remoteres/run.py --only structure
python3 bench/l3/remoteres/run.py --only cases --seed 1 --random 4000
python3 bench/l3/remoteres/run.py --only mutants              # add --no-verify to make the cases kill them
python3 bench/l3/remoteres/run.py --only perf --rounds 9 --cells M,L,tiny
```

`--only mutants` runs the cases first. The structure check compares types and functions of `root.pruv` with the hand
Rust (order, loops, ifs, matches, equality tests, pushes, set calls). Perf smoke: 1,000 rows (M), 100,000 paths (L),
phone engine decision loop (tiny), with allocations, peak heap and max RSS. Generated files go to `work/`.

## Results (2026-12-11, LMAP-ACA, main eec04644)

- Cases: 4035 (4000 random with seed 1, 11 earlier fixed, 24 new fixed), 0 differences on hand, rs/rust and rs/llvm.
- Mutants: 7. With the verifier 5 are rejected and 2 killed by cases; with `--no-verify` all 7 are killed by cases.
- Structure: 0 differences (8 functions, 2 types).
- Perf smoke (PC Linux, 9 rounds; Pruv / hand):

| cell | rs/rust time | rs/llvm time | peak heap rs/rust, rs/llvm | max RSS rs/rust, rs/llvm |
|---|---|---|---|---|
| `row_keep` M | 1.006 | 0.954 | 1.00, 1.00 | 1.00, 1.00 |
| `temp_only_paths` L | 0.987 | 1.900 | 1.00, 4.14 | 1.00, 1.59 |
| `status_keep` L | 1.002 | 2.174 | 1.00, 4.14 | 1.00, 1.59 |
| `phone_engine_keep` tiny | 1.000 | 1.000 | no heap | 1.00, 1.00 |

The two rs/llvm L cells come from the runtime string set (wider slots, old table kept while growing; GAPS LMAPACA-P1 / P2,
family LMAPLU-P1).
