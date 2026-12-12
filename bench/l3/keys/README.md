# LMAP-G: desktop keys and quit

Lair source: `/Users/spica4345/Projects/lair` at commit **657ef63e** (read only, through `git show`).
Plan: `docs/LAIR_PORT_MAP.md`, LMAP-F..J row 2.

## Pieces

| Lair | Port (hand/keys.rs and root.pruv, same names) |
|---|---|
| `src/desktop/secure-desktop/keymap.ts` `secureKey(code)` | `secure_key(code) -> Option<SecureKey>`: `single_key` (48-name byte-loop table, TS order), `char_range_key` (Key / Digit / Numpad prefix + one byte), `function_key` (F1..F24) |
| `src/desktop/quit-wait.ts` `waitForQuit` decision | `start_pid(record, gone)` (= `readInstancePid`), `quit_tick(...) -> Tick` (one `setInterval` callback), `still_changed` (= `recordStillChanged`), `exit_code(decision)` |

The quit port is the decision only. The caller does the IO and passes the values in: `readRecord` becomes
`Record { Missing, Unreadable, Pid }`, `readOutcome` becomes `Seen { Absent, Received, Busy, Cancelled, Other }`,
`processGone` becomes `gone: bool`, and the second instance read (`recordStillChanged`) becomes `recheck`. Not
ported: the file IO, `isQuitId`, `cleanStaleQuitRequests` and the console messages. These are outside the named
piece.

## How to run

```
python3 bench/l3/keys/run.py --only cases     # Node judge on 657ef63e vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/keys/run.py --only mutants   # 14 string mutants of root.pruv
python3 bench/l3/keys/run.py --only perf --rounds 21
```

Needs the Lair checkout to read 657ef63e (or `--lair-copy DIR` holding the two files), Node 26
(`stripTypeScriptTypes`), and the pruvc / rustc / LLVM setup of `bench/l3/supervisor/common.py`. Output goes to
`work/` (ignored).

`judge.mjs` runs the TS as written:
- `keymap.ts` gets `export { KEYS }` appended so `run.py` can check the port's table against it.
- `quit-wait.ts` has only its two import lines swapped for stubs over a scripted world: the instance.json reads, the
  result file, `process.kill` (ESRCH / EPERM / alive), `Date.now` and `setInterval`.
- The real `waitForQuit` is then stepped one tick at a time.
- The exit reason is read from the exit code plus the console message.

## Structure (hand vs generated Rust): 0 differences

| fn | hand | generated (rs/rust) |
|---|---|---|
| `same_text`, `starts_with` | byte loop, early `false` | same loop (`get_unchecked` from the proven bound) |
| `single_key` | local `[&str;48]`, `[i64;48]`, `[bool;48]`, index loop | same three local arrays and loop |
| `char_range_key` | local prefix / lo / hi / first arrays, length + prefix test, last byte | same |
| `function_key` | length, `F`, d1 1..9, optional d2, n <= 24 | same |
| `secure_key` | two `match ... Some(k) => return` then `function_key` | same, plus the entry `str` length check (2^40, cold) |
| `start_pid` | `match` with guard arm `Pid(pid) if !gone` | arms per variant, guard as `if/else` (same branches) |
| `still_changed`, `exit_code` | `match` | same (`Gone \| RecordChanged` printed as two arms) |
| `quit_tick` | grace update, `now_delivered`, ordered early returns, `match grace` | same order; entry adds the two `requires` checks (times 0..2^53) |

The two entry additions are contract checks, not shape changes. The VK values are written in decimal in Pruv and
in hex in hand.

## Intent / bug / accident (TS behaviour)

| Behaviour | Class | Port |
|---|---|---|
| `hasOwnProperty`: `toString`, `__proto__`, `constructor` are not keys | intent | table lookup, none |
| F range is `F${n}` (no `F01`, no `F25`), ranges are exactly one byte (`KeyAA`, `Keya`, `Numpad10` none) | intent | byte tests |
| Unreadable record neither starts nor clears the grace | intent (source comment) | `record != Unreadable` |
| Unreadable recheck counts as "not changed", so the grace resets and waiting continues | intent (conservative) | `still_changed` false |
| EPERM from `kill(pid, 0)` counts as alive, only ESRCH is gone | intent | caller maps to `gone` |
| `cancelled` beats `gone` in the same tick; any outcome counts as delivered, `busy` keeps waiting | intent | same order |
| A tick that resets the grace skips the 15 s / 300 s checks for that tick (the `else if` chain); the next tick catches it | accident (kept) | returns `Wait` |
| `Date.now()` is read several times per tick | accident | one `now`; the judge's clock is fixed per tick, so it is equal |
| `readOutcome` of `null` is absent, of `7` / `[]` / `{}` / `{"outcome":"done"}` is "other" (not delivered) | accident of `JSON.parse(...).outcome` | caller maps to `Seen::Absent` / `Seen::Other` |
| A pid above 2^63 (`Number.isInteger(1e20)`) would be a pid in TS | accident, out of domain | not generated; i64 pid |

Known differences in the generated cases: none. So no spec judge was needed; `KNOWN` in run.py is empty.

## Results (2026-12-04, Mac; the PC Linux lane was busy, `linuxrun.sh` exit 91, PC cpu 88%)

Cases (seed 1, 2000 random of each kind): 4938 cases (K 2658, Q 2280). The quit endings were wait 366,
changed 201, gone 177, norecord 530, cancelled 324, timeout 35 and nodelivery 647.
- rs/rust: **0** unexplained differences.
- rs/llvm: **0** unexplained differences.
- Table check: the 48 single names and the 70 range names match the TS `KEYS`, in order.

Contracts:
- Exact pins on `char_range_key`, `function_key`, `start_pid`, `still_changed` and `exit_code`.
- `quit_tick` has a full decision table: `delivered`, each decision as an `==` condition, the wait-reset, and the
  grace updates.
- `single_key` names have no exact contract (LG-2, LG-6). There the result is pinned to the VK range and the judge
  covers it.

Mutants: 14 of 14 killed.
- 3 were detected by the judge: `delete_not_extended` 7 cases, `quote_vk` 2, `table_name_typo` 5. These are
  table edits that the contracts do not pin, per LG-2.
- 11 were rejected by the verifier (`ensures`): `key_range_hi`, `numpad_first`, `f_leading_zero`, `f_max_25`,
  `grace_lt`, `unreadable_starts_grace`, `busy_not_delivered`, `gone_before_cancel`, `recheck_unreadable_changed`,
  `timeout_code_5` and `start_ignores_gone`.

Perf: median ns over 21 rounds, ratio = Pruv / hand, allocations 0 / 0 everywhere, check sums equal. The Mac had
10 cpus at load 6.1-6.3, so it was not quiet; a quiet-lane rerun is carried.

| back end | cell | n | Pruv | hand | ratio |
|---|---|---|---|---|---|
| rs/rust | keys | 10 000 | 275 625 | 304 250 | 0.906 |
| rs/rust | quit | 10 000 | 31 166 | 30 666 | 1.016 |
| rs/rust | keys | 1 000 000 | 29 973 792 | 31 703 709 | 0.945 |
| rs/rust | quit | 1 000 000 | 9 333 125 | 9 480 833 | 0.984 |
| rs/llvm | keys | 10 000 | 349 292 | 308 166 | 1.133 |
| rs/llvm | quit | 10 000 | 76 375 | 33 209 | 2.300 |
| rs/llvm | keys | 1 000 000 | 36 094 042 | 31 737 083 | 1.137 |
| rs/llvm | quit | 1 000 000 | 11 143 166 | 9 632 583 | 1.157 |

rs/rust is at parity. On rs/llvm the entries are calls into a separate object, so `quit_tick` and `secure_key`
cannot be inlined into the loop (LG-4 / G4). This was measured and not worked around. The 2.3x at quit M is a 31 µs
cell, where per-call overhead dominates.
