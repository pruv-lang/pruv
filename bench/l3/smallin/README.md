# smallin

This bench checks 14 request kinds of session-parent, command-allows, attachment-clips, cli, settings-compare, budget and session-approval under Lair `b7af0679` `src/backend/inputs/`. It uses the judge and driver format of `bench/l3/viewinput` and its ID and UTF-16 check algorithms. The hand Rust string walks use `u8` and `usize`.

The host tells objects, arrays, types and field presence apart and assembles the returned object on success. To match the Valibot object check, an array is also an object candidate. A non-string ID is passed as an empty string. Offsets and limits carry a separate integer flag, and an integer outside the i64 range is represented as a same-signed value beyond the check boundary. The settings key and element-fact slices must have the same length. Element facts are 0 normal, 1 not an object, 2 no string key, 3 no value field. The contents of an explicitly present value are not restricted.

Limit sources: CLI 200 (`src/shared/cli-door.ts:108`), change list 64 and key 100 UTF-16 units (`src/backend/inputs/settings-compare.ts:7–8`), offset 2⁵³−1 (`Number.isSafeInteger` in `src/backend/inputs/command-allows.ts:7`). Size follows `src/shared/schedule-lists.ts:35`, re-exported by `src/shared/request-budget.ts:2,5`. Approval follows `src/shared/core-types.ts:2` and `src/backend/inputs/common.ts:99`, and IDs follow `src/backend/requests/common.ts:71`.

## Input codes

| Item | Code |
| --- | --- |
| session-parent kind | 1 set parent, 2 clear parent, 3 list children, 4 report to parent, 5 local handoff draft |
| command-allows kind | 1 list, 2 delete |
| attachment-clips kind | 1 delete clip, 2 set scene |
| settings kind | 1 read, 2 write |
| budget choice | 1 extend, 2 end |
| budget size | 0 omitted, 1 number 1, 2 number 2, 3 number 4, 4 number 8, 5 unlimited |
| approval | 0 null, 1 ask, 2 workspace, 3 full |

An unknown request passed as a numeric kind is 0, and an unrecognized choice, size or approval value is -1. For the fixed kinds cli, budget and approval the host admits only the matching request.

## Return codes

0 is success. The codes below are the first failure of each schema.

| Entry point | Failure codes |
| --- | --- |
| session_parent_verdict | 1 kind, 2 object, 3 sessionId, 4 parentSessionId, 5 turnId |
| command_allows_verdict | 1 kind, 2 object, 3 sessionId, 4 offset, 5 allowId |
| attachment_clips_verdict | 1 kind, 2 object, 3 sessionId, 4 clipId, 5 attachmentId, 6 included type |
| cli_verdict | 2 object, 3 number type, 4 integer check, 5 minimum, 6 maximum |
| settings_compare_verdict | 1 kind, 2 object, 3 changes array, 4 element object, 5 key type, 6 key length, 7 value missing, 8 list length, 9 confirmed |
| budget_verdict | 2 object, 3 sessionId, 4 budgetId, 5 choice, 6 size |
| session_approval_verdict | 2 object, 3 sessionId, 4 approval |

## Run

```sh
python3 bench/l3/smallin/run.py --prepare-lair bench/l3/smallin/.lair-copy
python3 bench/l3/smallin/run.py --lair-copy bench/l3/smallin/.lair-copy
```

The default run includes the case comparison on both backends, a performance smoke and the rs/rust mutant checks. `--only cases`, `--only mutants` and `--only perf` run them separately. Without `--lair-copy` the pinned source is read from the local Lair repository. If `SMALLIN_VALIBOT` is set to the absolute path of a Valibot ESM file, acceptance is also compared against the real Valibot.
