# LMAP-LS: schedule and task-action request input checks

Pinned Lair source: commit `8bd72631`, `src/backend/inputs/schedules.ts` (read with `git show`). Pruv base: `2e90513a`.
Hand Rust walks bytes as `u8` with `usize` indexes and UTF-16 counts. `digit`, `lower_hex`, `id_byte`, `id_ok`, `width`
and `utf16_fits` are copied from [viewinput](../viewinput/root.pruv).

| Lair lines | Ported |
| --- | --- |
| 12-25, 27-65 | schedule ids and refs, 5 actions, save/link/precheck/local-log/action/list/finish verdicts |
| 81-88, 160-201 | 14 task request kinds: code switch, default rejects |
| 90-108, 126 | settings patch, deliver/chain, dry-run/retry/shot/wait-answer verdicts |
| 109-124 | export id array (1..100), import header, task and need checks |
| 133-158 | import item index of the first issue, keep codes for settings and bundle |
| `backend/requests/common.ts:71`, `backend/inputs/common.ts:89-94` | UUID regex as a byte check; Node uses the real `fits` and `idSchema` |
| `shared/schedules.ts:9`, `shared/task-actions.ts:28-37` | command 2200, prefix 4200, deliver session / need label 200, need name 64, value 4000 UTF-16 units, 20 wait-answer keys, 20 needs per task |

Host side (not ported): reading `unknown`, request kind strings and reader table, building returned objects, valibot,
`checkScheduleInput`, `checkScheduleChat`, `rejectInput`, `describeReceived`, message text. The host passes
`unknown`-type facts, the record keys in order, the sign of a local-log offset (-1 or 0), and the import version as
(safe-integer flag, value).

## Known differences and contract gaps
- No judged differences. A lone UTF-16 surrogate is sent as U+FFFD; length and ASCII results are unchanged, and lone-surrogate
  boundaries are still compared against Node.
- `utf16_fits` (root.pruv:43) and `text_ok` (root.pruv:124) pin ASCII boundaries exactly; the exact UTF-16 total over mixed
  UTF-8 is a contract gap (LGCF-E1 loop fns not callable in contracts, LMAPKF-C1), checked by Node cases.
- Smoke rows: LMAPIZ-P1 / LMAPGC-P1 / LMAPEK-P1 (`Vec<String>` entry), LMAPJE-P1 / LMAPKR-P1 (tiny cross-object call).

## Run
From the repository root (Node needs `node:module.stripTypeScriptTypes`):
```sh
python3 bench/l3/schedulein/run.py --make-lair-copy bench/l3/schedulein/lair-copy   # on a machine with Lair
python3 bench/l3/schedulein/run.py --lair-copy bench/l3/schedulein/lair-copy --only cases|mutants
python3 bench/l3/schedulein/run.py --lair-copy bench/l3/schedulein/lair-copy --only perf --rounds 5
```
`lair-copy/` holds `src/backend/inputs/{common,schedules}.ts`, `src/backend/requests/common.ts`, `src/shared/{schedules,task-actions}.ts`
and `valibot/index.mjs`. The judge asserts the Lair lines in `lair-lines.ts` against the copy, strips types, and runs real valibot.
`--seed` / `--random` (defaults 2026 / 250) reproduce random cases.

## Results (PC Linux, 2026-12-06)
1381 cases: hand, rs/rust and rs/llvm all 0 unexplained against Node. Mutants 6/6 killed by the verifier.
`id_rows_new` validates the export ids once and stores them in the sealed `IdRows` record (R-6f-20);
`export_verdict` borrows it, like hand Rust's `IdRows` newtype. Timed export cells reuse a record built once.

Perf smoke, PC Linux, 9 rounds alternating, 3 runs, 2026-12-06, Pruv/hand:
rs/rust export ids M 0.86-0.87x, L 0.85-0.86x, settings M 0.92-0.93x, tiny 1.00x, build (clone + record + check) 1.00-1.01x;
rs/llvm export ids M 0.97-0.98x, L 0.96-0.99x, settings M 0.97-0.98x, tiny 0.95-1.00x, build 1.51-1.53x.
Before the port rs/llvm export ids M/L were 1.27x/1.24x. The one cell over 1.0x is the one-time rs/llvm
constructor crossing of `Vec<String>`. Memory is not measured by this harness (both lanes move the same Vec into the record).
