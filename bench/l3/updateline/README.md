# Update status line port

Port of Lair commit `8bd72631`, `src/renderer/panels/update.ts` (types from
`src/shared/app-update.ts`). The host parses dates, reads the clock, runs Intl,
formats texts and touches the DOM. A "has" flag means the string is present and
non-empty.

| Source lines | Entry | Boundary |
| --- | --- | --- |
| 115–125 | `ago_unit` | Whole minutes to `Ago { unit, count }`. |
| 127–138 | `result_line` | Outcome and three flags to `template * 8 + detail`. |
| 154–157 | `with_restarting` | Changes two fields of an owned `Line`. |
| 160–162 | `shell_quote` | One walk over a borrowed `str` into one owned `String`. |
| 165–225 | `update_line` | Phase and flags to a `Line` of codes, branches in source order. |
| 185 | `base_name_start` | Backward `u8` walk with a `usize` index; the host takes `path[start..]`. |
| 209 | `percent` | Integer floor, capped at 100. |

## Codes

| Field | Codes in order from 0 |
| --- | --- |
| phase | off, idle, checking, available, downloading, verifying, ready, applying, error |
| waiting | none, install, other |
| startup | none, confirmed, observing |
| Ago.unit | now, minute, hour, day |
| outcome | none, updated, rolled-back, held, unknown |
| result template | empty, updated, rolledBack, held, unconfirmed, notVerified |
| Line.text | finishingWait, otherWindowWait, off (given reason), off (default), checking, updatedChecked, observingChecked, idleChecked, confirmed, observing, idleNever, savedSandbox, savedDeb, availableSandbox, availableLink, availableVersion, availableUnknown, preparingPercent, preparing, readyApply, readyManual, finishing, error, restarting |
| Line.tone | ok, busy, action, error, neutral |
| Line.button | none, check, download, cancel, apply, folder |
| Line.label | none, btn.check, btn.cancelCheck, btn.get, btn.update, btn.restart, btn.retry |
| Line.bar | none, percent, wait |

Detail bits: 1 reason, 2 log, 4 previous path; empty and updated carry none.
`percent` is filled only with the percent bar; `total <= 0` gives the wait bar.
For the deb text the host shell-quotes `"./" + file`.

## Known differences and proof scope

- KD-1: the TypeScript computes `Math.floor(received / total * 100)` in f64.
  The port floors the exact ratio (29/100: Node 28, port 29). The judge computes
  these cases with BigInt, counts them apart and compares every other field.
- `shell_quote` proves the two outer quotes and
  `len(s) + 2 <= len(result) <= 4 * len(s) + 2`. The exact length
  `len(s) + 2 + 3 * quotes` was rejected (`invariant_preserved`); the likely
  cause is that a `chars()` walk gives no facts about the bytes inside a
  multi-byte scalar. Output bytes are compared with the TypeScript per case.
- The source shape of `base_name_start` matches hand Rust. The generated Rust
  still converts through `i64` for `len` and the byte read.

## Running

```sh
python3 bench/l3/updateline/run.py --only cases --lair-copy DIR
python3 bench/l3/updateline/run.py --only mutants --lair-copy DIR
python3 bench/l3/updateline/run.py --only perf --rounds 7
```

Without `--only` both back ends run everything. `DIR` holds
`src/renderer/panels/update.ts` at the pinned commit; without `--lair-copy` the
runner uses `git show`. The excerpt (lines 115–225) goes to `work/`, and the
judge checks it line by line against `lair-lines.ts` before loading it with host
stubs. `--hand-only` checks hand Rust alone; `--seed` and `--random` control the
random cases. Perf is skipped on macOS.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 2.3-2.4 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | update_line tiny | 0.268 (0.266-0.270) | at or under hand |
| rs/rust | shell_quote M | 1.072 (1.070-1.076) | over hand in every run |
| rs/llvm | update_line tiny | 1.099 (1.082-1.125) | over hand in every run |
| rs/llvm | shell_quote M | 1.167 (1.156-1.175) | over hand in every run |
