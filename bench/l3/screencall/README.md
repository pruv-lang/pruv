# Screen command call check and app instruction sections

Ports the decision half of Lair `src/logic/screen-command-call.ts` and `src/logic/app-instructions.ts` (with line 90 of
`src/shared/app-action-wire.ts`) at commit `6e7cbdaa`. `judge.mjs` checks the source lines it uses one by one, replaces
the imports with local stubs and runs the result with Node's TypeScript type stripping. The app instruction stubs return
each section's code as a string, and the judge compares the section order by splitting the real output on blank lines.

| File | Role |
| --- | --- |
| `root.pruv`, `pruv.json` | Pruv implementation with contracts, and its manifest |
| `hand/screencall.rs` | Hand-written Rust with the same function order and control flow |
| `harness.rs` | Shared input handling and perf measurement for both implementations |
| `judge.mjs`, `run.py` | Lair oracle, case generation, back-end runs, mutant verdicts |

## Host mapping

- The JS host does the truthiness test on the call, the field type tests, the empty call id test and the session state
  encoding (undefined 0, string 1, anything else 2).
- The host also does the array and prototype tests on the arguments. A plain object (`Object.prototype` or a null
  prototype) is encoded as 1. The values of its own enumerable string keys are read with `Object.values` and encoded as
  string 0, boolean 1, finite number 2, anything else 3. For an object with only valid kinds, the byte length comes from
  `JSON.stringify` and `TextEncoder`.
- For each time the host passes whether it is finite and whether it is >= 0, and it passes `windowHidden === true`.
  A result of -1 becomes null. Otherwise the host takes the original call id and command and adds session id (1),
  args (2), remaining time (4), deadline (8) and window hidden (16) according to the mask. The comparison uses Node's
  deep strict equality, so signed zero and object prototypes are kept.
- App instruction options are passed as `option !== false`, and the engine as `engine === 'codex'`. The host maps the
  section codes to the real `engineText` tables, delimiters and blank-line joining. `appInstructionsViewNote`, a single
  table lookup, stays in the host.

## How to run

Needs Node 22.18 or later, an existing `pruvc` binary, and the Rust and LLVM tools. Run from this directory.

```sh
export PRUVC_RS=/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc
python3 run.py --only cases --hand-only
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only perf --rounds 11
```

By default the oracle reads the local Lair repository with `git show`. `--lair-copy DIR` reads a source copy holding the
three files above at their original relative paths. `--seed` and `--random` control the random cases. Without `--only`,
all three modes run. The perf mode alternates the order of hand Rust and Pruv and prints the ratio of their medians;
there is no pass threshold on the ratio.

## Perf (smoke, PC Linux)

11 rounds, Pruv / hand Rust median. These are smoke numbers, not counted measurements.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `args_ok` L | 1.125 | 1.028 |
| `section_codes` M | 1.025 | 0.707 |

## Known differences

| Target | Confirmed difference |
| --- | --- |
| Call results and app instruction section order | none |

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 27.0-50.4 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | args_ok L: median | 0.978 (0.965-1.070) | noise band (under median) |
| rs/rust | section_codes M: median | 1.009 (0.991-1.020) | noise band (over median) |
| rs/llvm | args_ok L: median | 0.976 (0.940-1.000) | at or under hand |
| rs/llvm | section_codes M: median | 0.707 (0.698-0.709) | at or under hand |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 21.1-36.0 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | args_ok L: median | 0.997 (0.871-1.127) | noise band (under median) |
| rs/rust | section_codes M: median | 0.998 (0.924-1.004) | noise band (under median) |
| rs/llvm | args_ok L: median | 1.013 (0.961-1.117) | noise band (over median) |
| rs/llvm | section_codes M: median | 0.706 (0.686-0.800) | at or under hand |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.1-1.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | args_ok L: median | 1.001 (0.997-1.026) | noise band (over median) |
| rs/rust | section_codes M: median | 0.998 (0.992-1.008) | noise band (under median) |
| rs/llvm | args_ok L: median | 1.007 (0.987-1.010) | noise band (over median) |
| rs/llvm | section_codes M: median | 0.705 (0.689-0.710) | at or under hand |
