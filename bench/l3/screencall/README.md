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
