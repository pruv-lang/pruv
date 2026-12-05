# bench/l3/updowner (LMAP-ES): Lair update helper owner checks (claim, process start, helper state)

Lair source: /Users/spica4345/Projects/lair at commit **5ee126a9**, file `src/desktop/update/owner.ts` (the decision
half). The Lair repo is read only; `run.py` reads the file with `git show`. `days_from_civil`, `days_are` and
`EPOCH_DAYS` are copied unchanged from bench/l3/isotime/root.pruv (cited in root.pruv).

## Pieces
| Lair (src/desktop/update/owner.ts) | Port (hand/updowner.rs = root.pruv) |
|---|---|
| `linuxStartOf` | `ticks_of(start)` (`/^[0-9]+$/` + `Number`, capped at 2^53), `btime_of(proc)` (multiline `/^btime\s+([0-9]+)\s*$/m`, one byte walk, `btime_at`, `num_of`), `linux_start_ms(stat, ticks, btime)`: >= 0 ms, -1 gone, -2 unknown |
| `linuxClaimOf` | `linux_claim_code(has_pid, pid, has_start, start_safe, start, live)`; the host parses the JSON and passes the `linux_start_ms` code of the pid as `live` |
| `readErrorState` | `read_error_code(err)` |
| `pidAlive` | `pid_valid(is_int, pid)`, `pid_alive_of(is_int, pid, kill_err)`; `process.kill` stays in the host |
| `sameStart` | `same_start(a, b, platform)` (integer ms, KD-4) |
| `MONTHS`, `macStart` | `month_of(a, b, c)`, `trim_start` / `trim_end` (borrowed range), `mac_start_ms(text)`, `mac_start_code(has_error, exit_code, killed, signaled, text)`: 0 start, 1 gone, 3 unknown |
| `windowsStart` | `windows_start_ms(text)`, `windows_start_code(has_error, text)`: 0 start, 1 gone, 2 foreign, 3 unknown |
| `startOf` | `start_route(platform, pid_int, pid)`: 0 unknown now, 1 mac ps, 2 windows PowerShell, 3 linux /proc |
| `windowsClaim` | `windows_claim_code(err)` |
| `claimState` | `claim_code(platform, read_err, linux_claim, present, win_err, mac_status)`: 0 held, 1 free, 2 absent, 3 unknown; `mac_status` -1 = `null` (timeout) |
| `helperStateOf` | `helper_state_code(claim, stage_started, alive)`: 0 running, 1 starting, 2 unverified, 3 gone |

- Codes: platform 0 darwin, 1 win32, 2 linux, -1 other; error 0 none, 1 ENOENT, 2 EBUSY, 3 EPERM, 4 other; stat 0
  alive, 1 gone, 3 other.
- Not ported (host): `readFileSync`, `execFile` / `spawnSync`, `process.kill`, `JSON.parse`, `ownStartMs`,
  `claimStateAsync` / `linuxStartAsync`, `procStatOf`, the `MAC_CLAIM_TEST` script text, `helperState` (the I/O
  wrapper). The claim fields reach the port as flags + i64 (`has_pid` = an integer number, `has_start` = a number,
  `start_safe` = `Number.isSafeInteger`), so there is no f64 here.

## Known differences (spec judge `judge.mjs --spec`)
- **KD-1 (accident):** JS `\s` and the multiline `^` / `$` also take Unicode spaces and U+2028 / U+2029; the port reads
  ASCII whitespace and `\n` / `\r` only. The spec judge turns those characters into `#`.
- **KD-2 (bug):** `Date.UTC` maps years 0..99 to 1900..1999; the port keeps the written year (spec judge: `Date.UTC`
  shifted by 400 years and back).
- **KD-3 (bug):** a Windows `start N` over 2^53 - 1 is an imprecise float in TS; the port says unknown.
- **KD-4 (accident):** `sameStart` gets fractional ms from Electron on mac / win; the host truncates to integer ms.

## How to run
```
python3 bench/l3/updowner/run.py --only cases       # Node judge vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/updowner/run.py --only mutants     # 23 string mutants of root.pruv (--mutant NAME for some)
python3 bench/l3/updowner/run.py --only structure   # fn names / order and loops, ifs, returns per fn vs hand
python3 bench/l3/updowner/run.py --only perf        # smoke: mac_start_ms L, btime_of L, linux_claim_code L
```
- `--lair-copy DIR` is for lanes without the Lair repo. DIR must hold `src/desktop/update/owner.ts` at 5ee126a9.
- On the PC Linux lane: `work/gate/linuxrun.sh -- 'python3 bench/l3/updowner/run.py --only cases --lair-copy <copy>'`
  (exit 90-93 = no lane, run on the Mac).
- `--seed` defaults to 1, `--random` to 800 random cases per piece on top of the boundary lists, `--rounds` to 7,
  `--sizes` to `100000,10000,100000`.
- Output goes to `work/`, which is ignored.
- `judge.mjs` runs the exact lines cut from the copy (LMAP-O form): 14 pieces, 113 lines; `run.py` checks that each cut
  is a run of lines of the copy. Types are stripped with `stripTypeScriptTypes`. The glue lines are not Lair code:
  `process`, `execFile`, `spawnSync`, `readFileSync`, `existsSync`, `openSync` / `closeSync`, `procStatOf`,
  `systemPowerShellPath` and `linuxStartAsync` are fakes that answer from the current case.

## Results (2026-12-05)
- Cases (Mac): 6,434 cases (M 1,668, C 887, S 875, W 860, L 858, K 800, H 288, A 108, R 90), 0 unexplained differences
  on rs/rust and rs/llvm. TS and spec judge differ on 239 cases; the port equals the spec judge there (W 168, M 33,
  L 31, S 5, K 2).
- Mutants: 23/23 killed (15 rejected by the contracts, 8 detected by the cases).
- Structure diff vs hand: 0 (28 fns).
- Perf (smoke, loaded Mac, load ~25-30, median of 7 rounds, ratio = Pruv / hand):

| cell | rs/rust | rs/llvm |
|---|---|---|
| mac_start_ms L 100,000 | 0.69 | 0.72 |
| btime_of L 10,000 (~3 KB /proc/stat) | 0.93 | 1.06 |
| linux_claim_code L 100,000 | 1.00 | 1.00 |

- No cell is at 1.5x hand; smoke only, counted in REMEAS-n.

## Contract limits
- A fn with a `str` param cannot be called in a contract, and contracts have no if-expression (implications instead).
- `mac_start_ms` pins only its range (`no_ms()` or the years 0000..9999 span); the exact ms is pinned by the cases and
  the month / day / year mutants.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.2-1.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | mac_start_ms_L | 0.760 (0.740-0.780) | at or under hand |
| rs/rust | btime_of_L | 0.610 (0.610-0.620) | at or under hand |
| rs/rust | linux_claim_code_L | 1.000 (1.000-1.040) | noise band (under median) |
| rs/llvm | mac_start_ms_L | 0.750 (0.750-0.760) | at or under hand |
| rs/llvm | btime_of_L | 0.590 (0.590-0.600) | at or under hand |
| rs/llvm | linux_claim_code_L | 1.020 (1.000-1.040) | noise band (over median) |
