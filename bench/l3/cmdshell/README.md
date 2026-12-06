# LMAP-EX: shell choice, command env, run outcome and the shell delegation guard (Lair command-run.ts, shell-delegation-guard.ts)

Hand Rust and a Pruv port with the same fns in the same order, judged by Node on the exact Lair lines at
**5ee126a9**, on both back ends (rs/rust, rs/llvm).

## Pieces

| Lair 5ee126a9 | port | entry |
|---|---|---|
| command-run.ts l17 `TRUSTED_SHELL_FOLDERS`, l26-41 `chooseShell` | fixed table walk, shell code 0 PowerShell / 1 the given `$SHELL` / 2 `/bin/zsh` / 3 `/bin/sh` | `shell_pick(platform: i64, given: str, real: str, is_file: bool, zsh: bool) -> i64` |
| l43-45 the posix args (`PATH='..'` guard prefix, `'` -> `'\''`) | one owned builder | `lc_arg(guard: str, command: str) -> String` |
| l30 the win32 `-Command` text | one owned builder | `ps_command(command: str) -> String` |
| l55 `MODEL_AUTH_ENV`, l62-66 `commandEnvironment` filter | byte walks with ASCII fold; a keep mask over the host key column | `env_keep(key: str) -> bool`, `env_keep_mask(keys: Vec<String>) -> Vec<i64>` |
| l105 `commandResultFile` | builder | `result_file(output: str) -> String` |
| l119-218 `runCommand` (the settled outcome) | event codes -> phase / stopped / reaped | `outcome_phase(event, run_sent, run_delivered, unconfirmed) -> i64`, `outcome_reaped(event, phase, reaped_field) -> bool`, `outcome_stopped(event, stop_sent, stopped_field) -> bool` |
| shell-delegation-guard.ts l13-15 | constants as fns | `exit_code() -> i64`, `message_ko() -> str`, `message_en() -> str` |
| l20, l67, l70 `shellGuardFolder` state | the decision only | `guard_active(count: i64) -> bool` |
| l24-29 `scriptText` | one owned builder (`'` quoting shared with `lc_arg`) | `script_text(win32: bool) -> String` |
| l32-37 `isGuardFile` | kind code + content compare | `guard_file_state(kind: i64, content: str, text: str) -> i64` (-1 undefined, 0 false, 1 true) |
| l40-45 `writeIfChanged`, l69 the mode | step code | `guard_mode(win32) -> i64`, `write_step(state, mode) -> i64` (0 skip + log, 1 write, 2 write + chmod, 3 chmod, 4 nothing) |
| l48-50 `guardFileName` | one suffix check with ASCII fold, builder | `guard_name(name: str, win32: bool) -> String` |
| l56-75 `prepareShellDelegationGuard` sets | write / remove slots over host columns | `guard_plan(wanted: Vec<String>, existing: Vec<String>) -> Vec<i64>` |

Private helpers (same in hand): `upper`, `starts`, `fold_at`, `no_terminator`, `push_quoted`, `own`, `under_trusted`,
`model_auth`. Platforms: 0 darwin, 1 linux, 2 win32, 3 other. Events: 0 fork threw, 1 ready timer, 2 run / stop send
threw, 3 exit with spawnError, 4 child error, 5 child exit without report, 6 exit report; phases 0 not-started,
1 reported, 2 unconfirmed.

Not ported (host): `realpathSync` / `statSync` / `existsSync` / `systemPowerShellPath`, the env object and
`claudeEnvironment`, fork / IPC / timers / the promise and the settle-once flags, `wire` texts and i18n,
readdir / lstat / read / write / chmod / rm / mkdir, `console.error`. harness.rs carries these host halves (`shell!`,
`command!`, `write_ops`, `prepare!`) and drives them with the same events and fake folder as the judge, so cases compare
the whole chooseShell result (shell, label, args), the env keep mask, the settled outcome and the fs op list of
writeIfChanged / prepareShellDelegationGuard.

Files: `hand/cmdshell.rs` (hand Rust), `root.pruv` + `pruv.json` (Pruv), `judge.mjs` (Node on the Lair lines),
`harness.rs` (cases + perf), `run.py` (runner).

## How to run

```
PRUVC_RS=<release pruvc> python3 bench/l3/cmdshell/run.py               # structure, cases, mutants, perf
python3 bench/l3/cmdshell/run.py --only cases|mutants|perf [--lair-copy DIR] [--seed N] [--random N] [--rounds N]
bash work/gate/linuxrun.sh -C <checkout> -- 'python3 bench/l3/cmdshell/run.py --only cases --lair-copy <dir in tree>'
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show 5ee126a9:<file>`), or `--lair-copy DIR` holding
`src/backend/command-run.ts` and `src/backend/shell-delegation-guard.ts`. The ranges (guard l13-75, command-run l11-218,
271 lines) are asserted by line number, first line and sha256 before `lair.ts` is written. Perf runs on the Mac.

## Design

- Unit choice (ASCII fold is exact): `MODEL_AUTH_ENV`, `/^LAIR_(NEXT|REMOTE)_/i` and the guard suffix regex use `/i`
  without `u`, whose Canonicalize never maps a non-ASCII char onto ASCII (`K` U+212A, `ſ` U+017F, `İ` U+0130 stay
  apart), so a per-byte ASCII upper gives the same hits. The cases feed those chars.
- `.*` in `MODEL_AUTH_ENV` does not match `\n`, `\r`, U+2028, U+2029 and `$` has no `m` flag: `no_terminator` walks the
  tail bytes for exactly those four.
- `chooseShell`'s `given.startsWith('/')` is implied by the trusted table (every entry starts with `/`).
- `env_keep_mask` and `guard_plan` take host columns (LMAPAM-P1); the env object and readdir stay host.
- `guard_plan` uses one `HashSet<String>`; Pruv's set takes owned keys and a `Vec<String>` element is only a borrowed
  `str` argument, so the port copies each element through `own` (hand copies the wanted names the same way and looks
  existing names up by `&str`; perf below). Dedup / membership facts are pinned by cases + mutants (LMAPDT-G2).

## Contracts

- `shell_pick`: win32 is exactly 0; other platforms 1..3; not a file gives exactly 2 with zsh, 3 without; 1 implies a
  file and absolute given / real paths.
- `lc_arg`: no guard gives exactly the command length; with a guard between len(guard) + len(command) + 29 and
  4 * len(guard) + len(command) + 29. `ps_command`, `result_file`: exact lengths (+138, +12).
- `env_keep`: keys under 4 bytes are kept. `env_keep_mask`: one 0/1 per key.
- `outcome_phase` / `outcome_reaped` / `outcome_stopped`: the result per event, both directions (exact).
- `exit_code` 64, message lengths 119 / 120 bytes, `guard_active` iff count > 0, `guard_mode` 420 / 493.
- `script_text`: win32 302..320 bytes, posix 298..680. `guard_file_state`: -1 iff kind 0, 0 for kinds 2 / 3 and for a
  different-length content. `write_step`: the step per state x mode (exact). `guard_name`: posix keeps the length,
  win32 +4, +1 or +0. `guard_plan`: len(wanted) + len(existing) slots of 0 / 1.
- Gap: membership and "first occurrence" are not provable (LMAPDT-G2), `guard_name`'s cut and `env_keep`'s table hits
  are pinned by the cases and mutants, not by ensures.

## Intent / bug / accident

| behaviour | class | port |
|---|---|---|
| a `$SHELL` outside the four trusted folders, or whose realpath leaves them, falls back to zsh / sh | intent | same |
| model auth / `LAIR_NEXT_` / `LAIR_REMOTE_` / `ELECTRON_RUN_AS_NODE` / `NODE_OPTIONS` keys are dropped | intent | same |
| a model-auth head key with a line terminator in its tail (`ANTHROPIC_A\nB`) is kept (regex `.` / `$`) | accident, kept | same (`no_terminator`) |
| `/i` without `u` folds ASCII only | accident, kept | same |
| `stopped` is true when the report has any `stopped` field, even `false` (`!== undefined`) | accident, kept | same (`outcome_stopped`) |
| `reaped` is true for any report value but literal `false` (`'no'`, absent) | accident, kept | same (`reaped_field`) |
| a spawn error is unconfirmed only for literal `true` (`'true'` is not) | intent | same |
| a run send that throws settles not-started; a stop send that throws after delivery settles unconfirmed | intent | same |
| `isGuardFile` read failure counts as not a guard: the file is left and logged, never overwritten | intent | same |
| an old guard file is removed only when its content is exactly the current script | intent | same |
| a win32 name with a guard suffix drops one suffix (`a.sh.cmd` -> `a.sh.cmd`, `a.cmd.cmd` -> `a.cmd.cmd`) | intent | same |

The judge's spec column equals the TS column: no KD row.

## Results (2026-12-05)

Mac (default `--random 3000`): 17,529 cases (S 5,448 / V 3,341 / F 6 / T 2 / N 1,082 / I 16 / W 80 / P 3,288 /
C 4,266), 0 where the spec column differs from the TS, rs/rust 0 and rs/llvm 0 unexplained differences (hand and Pruv).
Mutants 24 / 24 killed: 14 detected by the cases, 10 rejected by the verifier (ensures 8, index_oob 1,
invariant_preserved 1). Structure: 27 fns, same names in the same order.

Perf (smoke, loaded; Mac, load average 22, 11 rounds, median, Pruv / hand):

| cell | rs/rust | rs/llvm | allocs per round (Pruv / hand) |
|---|---|---|---|
| env_keep L (100,000 keys) | 0.974 | 0.929 | 0 / 0 |
| guard_name L (100,000 names) | 0.995 | 0.992 | 135,861 / 135,861 |
| guard_plan M (1,000 calls over 200 files) | 1.929 | 1.590 | 212,000 / 52,000 |

env_keep and guard_name: smoke only, counted in REMEAS-n. guard_plan >= 1.5x: the `own` copy of each existing name
before `set_contains` (160 extra allocations per call, both back ends), see NOTES and GAPS LMAPEX-P1.

## Perf (PC Linux, REMEAS-2, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | keep cell=L | 0.996 (0.992-1.017) | noise band (under median) |
| rs/rust | name cell=L | 0.982 (0.978-0.991) | at or under hand |
| rs/rust | plan cell=M | 1.043 (0.932-1.059) | noise band (over median) |
| rs/llvm | keep cell=L | 1.003 (0.982-1.023) | noise band (over median) |
| rs/llvm | name cell=L | 0.727 (0.712-0.739) | at or under hand |
| rs/llvm | plan cell=M | 0.822 (0.782-0.854) | at or under hand |

## Perf (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 7.8-8.9 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | keep cell=L | 1.002 (0.976-1.029) | noise band (over median) |
| rs/rust | name cell=L | 0.987 (0.975-0.994) | at or under hand |
| rs/rust | plan cell=M | 1.062 (1.019-1.077) | over hand in every run |
| rs/llvm | keep cell=L | 1.044 (1.031-1.053) | over hand in every run |
| rs/llvm | name cell=L | 0.710 (0.704-0.724) | at or under hand |
| rs/llvm | plan cell=M | 0.781 (0.780-0.837) | at or under hand |

## Perf (PC Linux, REMEAS-8, K=5)

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 1.4-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | keep cell=L | 1.007 (0.986-1.029) | noise band (over median) |
| rs/rust | name cell=L | 0.988 (0.972-1.014) | noise band (under median) |
| rs/rust | plan cell=M | 1.026 (1.015-1.040) | over hand in every run |
| rs/llvm | keep cell=L | 1.010 (0.988-1.034) | noise band (over median) |
| rs/llvm | name cell=L | 0.737 (0.712-0.744) | at or under hand |
| rs/llvm | plan cell=M | 0.814 (0.762-0.828) | at or under hand |
