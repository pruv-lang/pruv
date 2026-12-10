# skillqueuein: skill and session-list input validation (LMAP-MB, re-shaped in LMAP-ABK)

Rust and Pruv ports of the input readers of Lair `dc75b4738` `src/backend/inputs/skills.ts` and
`src/backend/inputs/session-list.ts`.

## Shapes

| Request | Entry | Accept / reject |
|---|---|---|
| skills-list | `skills_list(object, language, project: TextField, refresh: FlagField)` | `Result<(), ListFail>` |
| skill-translate-plan | `skill_translate_plan(list_id, language, stop)` | `Result<(), TranslateFail>` |
| skill-translate-run | `skill_translate_run(object, list_id, language, stop, target: Option<TranslateTarget>, fingerprint)` | `Result<TranslateKeep, TranslateFail>`; says which of `stop`, `target`, `fingerprint` are kept |
| lair-custom-skills-list | `lair_custom_skills_list(object, project, include_global)` | `Result<(), CustomListFail>` |
| lair-custom-skill-register | `lair_custom_skill_register(scope, project, folder, shape: ListShape, original_len, engines)` | `Result<RegisterScope, RegisterFail>`; global ignores the project ID |
| lair-custom-skill-set-enabled, -delete | `lair_custom_skill_set_enabled`, `lair_custom_skill_delete` | `Result<(), CustomFail>` |
| skills-off-restore | `skills_off_restore(engine, key)` | `Result<SkillEngine, RestoreFail>` |
| skill-read, skill-set-off | `skill_read`, `skill_set_off` | `Result<(), SkillFail>`, `Result<SkillEngine, SkillFail>` |
| snapshot | `snapshot(object, session, turns: TurnLimit, record_scope)` | `Result<bool, SnapshotFail>`; `Ok(true)` keeps `recordScope` |
| queue-edit, queue-cancel, queue-send | `queue_edit`, `queue_cancel`, `queue_send` | `Result<(), QueueFail>` |
| queue-resume, queue-clear, delete-session, undo-delete-session | the function of the same name | `Result<(), SessionFail>` |
| mark-seen | `mark_seen(session, through: ThroughField)` | `Result<(), SessionFail>` |
| end-temporary | `end_temporary(session, stop)` | `Result<bool, SessionFail>`; `Ok(true)` keeps `stop` |

A required ID is a string (the host sends `""` for a missing one, which is rejected either way); a field that may be
absent is a `TextField`, `FlagField`, `TurnLimit` or `ThroughField`. Words are parsed into `Language`, `SkillEngine`,
`CustomEngine`, `Engine` and `Scope` by the `*_of` functions. A target that is absent or not an object is `None`. An invalid target, fingerprint or recordScope is dropped,
not rejected. The engine list travels as its original length plus its real elements, so holes in a sparse array are
skipped.

Host-side, not ported (the harness answers them): `skills-off-list` and `mark-all-seen` read no input field;
`readRecordScope` and the date parse of `through` run in the host, and Pruv receives a `bool`. Field reads and
returned-object assembly also stay with the host.

## Sources

`run.py` asserts 12 ranges (187 lines) by line number and sha256; `judge.mjs` cuts the copy by the same ranges, strips
the TypeScript annotations and runs the result against a minimal Valibot stand-in. No Lair source line is kept here.

| Check | Source |
|---|---|
| Skill ID and custom skill ID | `src/backend/inputs/skills.ts:13-16`, `src/backend/input-limits.ts:8` |
| Language and engine list | `src/backend/inputs/skills.ts:17-18,24-25`, `src/backend/requests/skills.ts:51`, `src/shared/contracts.ts:466` |
| Translate target 200 units, fingerprint 800 units | `src/backend/inputs/skills.ts:10,49-59` |
| File path and restore key 1-4096 units | `src/backend/inputs/common.ts:42,117`, `src/backend/inputs/skills.ts:35` |
| Turn limit 1-100000, queue edit 50000 units, read-through stamp 40 units | `src/backend/inputs/session-list.ts:9-19`, `src/backend/inputs/common.ts:39` |
| UUID | `src/backend/requests/common.ts:71`, `src/backend/inputs/common.ts:94-96` |
| Record scope | `src/backend/session-record-view.ts:72-80` |

## Notes

| Item | Coverage |
|---|---|
| LMAPPLAN176-G1 | Enum parameters are passed by value. |
| LMAPKO-G1 | Pruv string indices, `vec_get` and byte values are i64; hand Rust uses u8 and usize. The structure check folds these. |
| LGCF-E1 | UTF-16 contracts pin ASCII boundaries; non-ASCII boundaries are checked by the Node comparison. |
| UTF-16 | A lone surrogate travels as U+FFFD; length and verdict are the same and the host reassembles the original string. |

The UUID check and the UTF-16 length count follow the byte walk of `bench/l3/viewinput`.

## Running

```sh
python3 bench/l3/skillqueuein/run.py                     # structure, cases (both back ends), perf, mutants
python3 bench/l3/skillqueuein/run.py --only structure
python3 bench/l3/skillqueuein/run.py --only cases
python3 bench/l3/skillqueuein/run.py --only mutants
python3 bench/l3/skillqueuein/run.py --only perf --rounds 9
```

The sources come from `git -C $LAIR_REPO show dc75b4738:<path>` (default `~/Projects/lair`). Without the Lair
repository, make a copy with `python3 work/gapfix14c7/prep_lair_copy.py bench/l3/skillqueuein` and pass
`--lair-copy DIR`.

## Results (2026-12-11, LMAP-GF29C: main 6f27c1be + `Option<TranslateTarget>`)

Mac: cases 4 688, 0 unexplained on rs/rust and rs/llvm, hand and Pruv; mutants 11/11 killed by the verifier;
structure 0 differences over 48 fns and 23 types. Performance smoke (PC Linux, 9 alternating rounds, Pruv / hand;
`custom_engines_M` on rs/llvm still allocates once, 3 B; every other cell 0 allocations):

| Cell | rs/rust | rs/llvm |
|---|---|---|
| translate_run_M | 1.006x | 1.140x |
| custom_engines_M | 0.995x | 2.126x |
| end_temporary_tiny | 1.005x | 1.109x |
| skills_list_tiny | 1.110x | 4.548x |
| queue_edit_L | 0.914x | 0.955x |

## Earlier results (2026-12-11, LMAP-ABK: main ef91abb7 + LMAP-ABJ ec74c023 + that re-port)

- Cases (Mac): 4 688 (3 797 generated, 891 fixed), 0 unexplained on rs/rust and rs/llvm, hand and Pruv.
- Mutants (Mac): 11/11 killed, all by the verifier.
- Structure (Mac): 0 differences over 48 fns and 24 types.

Performance smoke (PC Linux, 9 alternating rounds, Pruv / hand Rust; memory over 1M calls, 2000 calls for
`queue_edit_L`; 0 allocations on both sides unless noted; max RSS equal in every cell):

| Cell | rs/rust | rs/llvm | GAPS (rust, llvm) |
|---|---|---|---|
| translate_run_M | 1.005x | 1.169x | LMAPABK-P1, P4 |
| custom_engines_M | 1.002x | 2.206x (1 alloc, 3 B, once per process) | P2, P5 |
| end_temporary_tiny | 0.991x | 1.087x | -, P6 |
| skills_list_tiny | 1.106x | 4.440x (9.1 vs 2.0 ns) | P3, P7 |
| queue_edit_L | 0.955x | 0.950x | -, - |

The two rs/llvm cells over 1.5x come from the generated binding: `skills_list` views two `TextField` parameters around a
body of a few instructions, and `custom_engines` re-checks every `Vec<String>` element length on entry.
