# LMAP-DD: participant run rules

The pure rules of Lair's participant runs, ported from Lair commit `0db0d8f2` (`/Users/spica4345/Projects/lair`, read
only). The source files are `src/backend/participant-run.ts` and `src/shared/contracts.ts`.

| piece | Lair source | Pruv | entry |
|---|---|---|---|
| `ENGINE_IDS` | contracts.ts l472 | engine codes: codex 0, claude 1, agy 2, grok 3, opencode 4, kiro 5, qwen 6, gemini 7, copilot 8, cursor 9 | i64 params |
| `PARTICIPANT_RUN_ENGINES` | participant-run.ts l36 | `participant_run_engine_count` / `participant_run_engine(k)`, `run_engine` | table fns |
| `PARTICIPANT_KEY_PROVIDER` | l31 | `participant_key_provider(engine)`: anthropic 0, openai 1 | table fn |
| `participantProfile` | l43-.. | a fixed `str` | `pub fn participant_profile() -> str` |
| `ID_PATTERN`, `checkedId` | l162-175 | `id_byte`, `checked_id` (one byte loop) | `pub fn checked_id(value) -> bool` |
| `homesRoot` | same | `dir_len`, `homes_name`, `homes_root` | internal |
| `participantHomePath` | same | `part_suffix`, `root_path`, `home_root`, `joined` | `participant_home(dir, person, project, part) -> Result<String, i64>` on both back ends. Parts are 0 root, 1 home, 2 tmp, 3 claude, 4 codex. Err 1 means the person id is bad (checked first), Err 2 the project id. On rs/rust only there is also `participant_home_path(dir, person, project) -> ParticipantHome` |
| `insideHomes` | l499-502 | prefix byte compare, then `/`, then a length test | `pub fn inside_homes(dir, target) -> bool` |
| `participantProblem` | l554-588 | `has_engine`, `has_text`, `empty_text`, `permitted` | `pub fn participant_problem(15 params) -> i64`: 0 means ready; 1..12 are the TS branches in order |

`participant_problem` codes:

| code | meaning |
|---|---|
| 1 | engine unsupported |
| 2 | policy off |
| 3 | engine not in the policy |
| 4 | boundary still being checked |
| 5 | boundary has a `reasonI18n` |
| 6 | no boundary and no reason |
| 7 | plain reason |
| 8 | no permission |
| 9 | cleaning |
| 10 | needs a key |
| 11 | installing |
| 12 | engine missing |

The host keeps the callbacks, error texts and `WireError` building, `withJosa` and `ENGINE_LABELS`, and the fs / os /
async parts (probe, boundary memo, ensure, remove, engineDirectory). The redesign list is in the LMAP-DD notes.

Hand Rust came first (`hand/partrun.rs`), then `root.pruv`. Both have the same 22 functions in the same order
(structure diff 0). There is one shape difference: hand `participant_home_path` returns
`Result<ParticipantHome, i64>`, while Pruv `requires` valid ids and returns a bare struct (LMAPDD-G1, below).

## How to run

```
python3 bench/l3/partrun/run.py --only cases      # Node judge on the Lair lines, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/partrun/run.py --only mutants    # 15 mutants of root.pruv
python3 bench/l3/partrun/run.py --only perf       # problem / home cells, M = 10,000 and L = 1,000,000 calls
```

- **Lair source:** run.py checks every judged line range of the Lair files at `0db0d8f2` against a sha256 prefix. On a
  lane without the Lair repo, pass a folder holding `src/backend/participant-run.ts` and `src/shared/contracts.ts` at
  that commit with `--lair-copy DIR`.
- **Requirements:** Node 22.6+ (type stripping), cargo on PATH, and pruvc from `PRUVC_RS` or the checkout's
  `pruvc-rs/target/release`.
- **Path entry on rs/llvm:** rs/llvm builds `root.pruv` with the `@path-entry` block cut out, because an owned-field
  struct result has no C ABI there (LG-REC-OUT-F). Its `S` cases print `skip`.

## Results (2026-12-05)

Cases: 27,965, on the Mac and on the PC Linux lane. They break down as P 10,320, C 4,899, H 8,830, S 1,566, I 2,349
and F 1. Every `participant_problem` code 0..12 is reached. Both rs/rust and rs/llvm show 0 unexplained differences.
1,958 cases are judged by the KD-1 spec column, and rs/llvm skips 450 `S` cases.

Mutants: all 15 are killed. Two are caught by cases:
- `id_no_dash`
- `grant_first_only`

Twelve are rejected by `ensures`:
- `id_empty_ok`
- `root_dir_kept`
- `tmp_suffix`
- `inside_root_slash`
- `inside_no_sep`
- `claude_openai`
- `empty_reason_plain`
- `empty_pid_ok`
- `no_has_project`
- `cleaning_after_key`
- `no_installing`
- `i18n_after_reason`

One is rejected by an `invariant`:
- `policy_first_only`

Perf smoke (Mac, load 17, median of 9 rounds, ratio = Pruv / hand):

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L | allocs |
|---|---|---|---|---|---|
| problem | 1.143 | 1.122 | 1.591 | 1.594 | 0 / 0 |
| home | 0.945 | 0.989 | 0.480 | 0.475 | equal |

The rs/llvm problem cell is at least 1.5x hand. Its cause is the grant-project scan: each element costs a bounds-checked
get, a length test and a `memcmp` call. This is filed as GAPS LMAPDD-P1, in the same family as LMAPBZ-P1, LGLLVM7-O1
and LMAPAN-P2. The other cells are smoke only, counted in REMEAS-n.

## Known differences

- **KD-1:** a data dir that is not a normalized absolute path (a trailing `/`, `//`, `.` or `..` segments, a relative
  path, or `''`) is joined by concatenation in the port, where posix `path.join` would normalize it. The host always
  passes `path.resolve`d dirs. For these dirs the judge's spec column is concatenation.

## TS behaviour: intent, bug, accident

| behaviour | kind | port |
|---|---|---|
| Branch order: engine, policy, boundary, permission, cleaning, key, installing, missing | intent | kept, pinned by `ensures` |
| Person id checked before project id | intent | kept (Err 1 before Err 2) |
| `ID_PATTERN` `$` without `m`, so a trailing newline is rejected | intent | kept (the byte loop has no newline case) |
| `insideHomes` excludes the homes root itself and needs the separator | intent | kept |
| `!projectId`: `''` counts as missing | intent | kept (`None` or `''`) |
| An empty `boundary.reason` falls to the generic no-boundary text (code 6) | accident (falsy test), harmless | kept |
| `hasProject` / `cleaning` are called lazily behind short-circuits | accident of the callback form | eager values read in the same position; same result, because both are side-effect-free reads |
| `path.join` normalizes non-normalized dirs | accident (the host never passes them) | not kept: KD-1 |

No TS bug was found.

## Gaps

- **LMAPDD-G1:** a struct with owned fields cannot be a `Result`/`Option` entry payload. Pruv uses `requires` plus a
  bare struct instead.
- **LG-REC-OUT-F:** the struct entry is rs/rust only.
- **LMAPDD-P1:** rs/llvm problem perf.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | home n=10000 | 1.215 (1.175-1.293) | over hand in every run |
| rs/rust | problem n=10000 | 1.122 (0.747-1.178) | noise band (over median) |
| rs/rust | home n=1000000 | 1.244 (1.220-1.280) | over hand in every run |
| rs/rust | problem n=1000000 | 1.032 (1.017-1.064) | over hand in every run |
| rs/llvm | home n=10000 | 0.743 (0.674-0.750) | at or under hand |
| rs/llvm | problem n=10000 | 1.134 (1.103-1.161) | over hand in every run |
| rs/llvm | home n=1000000 | 0.714 (0.713-0.731) | at or under hand |
| rs/llvm | problem n=1000000 | 1.102 (1.082-1.165) | over hand in every run |
