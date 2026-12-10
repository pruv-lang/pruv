# LMAP-LS / LMAP-YK: schedule and task-action request input checks

Pinned Lair source: commit `dc75b47387aa08588e86098859d61bbf3e1d59a4`, `src/backend/inputs/schedules.ts` (read with
`git show`; no Lair text is stored here). Pruv base: `6c96d152`.
Hand Rust and Pruv use the same shape: `u8` bytes, `usize` positions and counts, enums for kinds and states, `Option`
for a missing action, task kind, version or index. `digit`, `lower_hex`, `id_byte`, `id_ok`, `width` and `utf16_fits`
follow [viewinput](../viewinput/root.pruv).

| Lair lines | Ported |
| --- | --- |
| `inputs/schedules.ts` 12-26 | schedule ids and refs, 5 actions, `chats: 'delete'` allowed only with action `delete` |
| 28-84 | save/link/precheck/local-log/action/list/finish verdicts; an edited save passes any schedule object |
| 86-93, 165-206 | 14 task request kinds, unknown kind rejects |
| 95-113, 130 | settings patch, deliver/chain, dry-run/retry/shot/wait-answer verdicts |
| 114-128 | export id array (1..100), import header, task and need checks |
| 133-163 | import item number of the first issue, keep results for settings and bundle |
| `backend/requests/common.ts:71`, `backend/inputs/common.ts:89-94` | UUID regex as a byte check; Node uses the real `fits` and `idSchema` |
| `shared/schedules.ts:11`, `shared/task-actions.ts:28-37` | command 2200, prefix 4200, deliver session / need label 200, need name 64, value 4000 UTF-16 units, 20 wait-answer keys, 20 needs per task |

## Structure (hand Rust and Pruv, function by function)

| Item | hand Rust and Pruv | Difference |
| --- | --- | --- |
| types | `Action`, `Chats`, `ScheduleArg`, `TextField`, `Field`, `Kept`, `Offset`, `TaskKind`; `IdRows { ids: Vec<String> }` | 0 |
| bytes and ids | `digit`, `lower_hex`, `id_byte`, `id_ok`, `width`, `utf16_fits(&str, usize)`, `ref_byte`, `schedule_ref_ok` | 0 |
| text | `action_of -> Option<Action>`, `text_max(TextField) -> usize`, `text_ok` | 0 |
| field states | `optional_ok`, `nullable_ok`, `keep -> bool`, `offset_ok(Offset)`, `settings_keep -> Kept` | 0 |
| schedule verdicts | `schedule_save_verdict(.., editing, .., ScheduleArg)`, `schedule_action_verdict(.., Option<Action>, .., Chats)`, link, precheck, log, list, finish | 0 |
| task verdicts | settings, deliver, chain, dry-run, shot, retry, wait field/answer, `transfer_count(usize)`, export, need(s), export deliver/action/item | 0 |
| import | `bundle_header_verdict(.., Option<i64>, ..)`, `import_verdict`, `import_item_index(bool, Option<usize>) -> Option<usize>`, `task_verdict(Option<TaskKind>, ..)` | 0 |

Hand Rust has no contracts; Pruv adds `requires`/`ensures` and loop invariants only.

Host side (not ported): reading `unknown`, request kind strings and reader table, building returned objects, valibot,
`checkScheduleInput`, `checkScheduleChat`, `rejectInput`, `describeReceived`, message text, the retained `id` of
`schedule-list`. The host passes `unknown`-type facts as the enums above, and the record keys in order. A save is
`editing` when `id` is present.

## Known differences and contract gaps
- No judged differences. A lone UTF-16 surrogate is sent as U+FFFD; length and ASCII results are unchanged, and lone-surrogate
  boundaries are still compared against Node.
- `utf16_fits` (root.pruv:52) and `text_ok` (root.pruv:135) pin ASCII boundaries exactly; the exact UTF-16 total over mixed
  UTF-8 is a contract gap (LGCF-E1 loop fns not callable in contracts, LMAPKF-C1), checked by Node cases.
- `text_ok` repeats the nine limits in its `ensures` because a contract cannot call `text_max`, which returns `usize`
  (LMAPYK-G1).

## Run
From the repository root (Node needs `node:module.stripTypeScriptTypes`). Keep the Lair copy outside the repository:
```sh
python3 bench/l3/schedulein/run.py --make-lair-copy /tmp/schedulein-lair   # on a machine with Lair
python3 bench/l3/schedulein/run.py --lair-copy /tmp/schedulein-lair --only cases
python3 bench/l3/schedulein/run.py --lair-copy /tmp/schedulein-lair --only mutants
python3 bench/l3/schedulein/run.py --only perf --rounds 9                  # needs no Lair copy
```
The copy holds `src/backend/inputs/{common,schedules}.ts`, `src/backend/requests/common.ts`,
`src/shared/{schedules,task-actions}.ts` from the pinned commit, and `valibot/index.mjs` taken from the Lair working
tree (not pinned by commit). The judge checks the line count and SHA-256 prefix of each used range, strips types, and
runs real valibot. `--seed` / `--random` (defaults 2026 / 250) reproduce random cases.

## Results (2026-12-10)
Mac: 2672 cases (seed 2026; 1239 of them fixed cases) and 10172 cases (seed 77, 4000 random rounds; the same 1239
fixed): hand, rs/rust and rs/llvm all 0 unexplained against Node. Mutants 10/10 killed (9 by the verifier, the
zero-based import number by 201 judged cases).
`id_rows_new` validates the export ids once and stores them in the sealed `IdRows` record (R-6f-20);
`export_verdict` borrows it, like hand Rust's `IdRows` newtype. Timed export cells reuse a record built once.

Perf smoke, PC Linux, tree `6c96d152` + this change, 9 alternating rounds, two runs, load 1.2, Pruv/hand:

| cell | rs/rust | rs/llvm |
| --- | --- | --- |
| export ids M (32) | 1.109x, 1.081x | 1.093x, 1.143x |
| export ids L (100) | 1.086x, 1.098x | 1.076x, 1.092x |
| settings verdict M | 0.991x, 0.994x | 0.996x, 0.990x |
| tiny offset verdict | 1.005x, 1.001x | 0.971x, 0.991x |
| action (parse + verdict) | 0.905x, 0.896x | 1.085x, 1.085x |
| export ids L build | 0.936x, 0.937x | 0.952x, 0.953x |

Allocations and peak heap are equal in every cell (0 except build: 2 020 000 allocations, 6000 bytes peak), and max RSS
is equal. Cells over 1.0x are GAPS rows LMAPYK-P1..P6.
