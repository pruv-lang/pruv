# LMAP-ED — session folder move refusal order (Lair `session-relocation.ts`)

Lair commit `38275d93`, file `src/backend/session-relocation.ts` (the decision half).

| Piece | Lair file:line | Here |
|---|---|---|
| `sessionRelocatable` | `src/backend/session-relocation.ts:58` | `pub fn relocatable` |
| `projectAfterMove` | `:68` | `pub fn project_after` (a code; the host takes the string) |
| `dispatchedTurn` | `:75` | `pub fn dispatched` |
| `folderLocked` | `:81` | `fn folder_locked` |
| `sessionBusyReason` | `:87` | `pub fn busy_reason` + `fn hold_hit` (terminal → delegation → apply → restore; restore = an admin write hold with `within` either way) |
| `busyError` | `:98` | the codes 1..4 (`busy_terminal` .. `busy_restore`) |
| `planMove` | `:114` | `pub fn plan_code` + `plan_no_folder`, `undo_matches` (0 ok, else the refusal code in TS order) |
| `commitMove` (record half) | `:150` | `relocations_keep(n)` (the `slice(-20)` start), `after_turn(n_turns)`, the noFolder / projectId field results as `plan_no_folder` / `project_after` |

Not ported: `within`, `policyProject`, `validateWorkspace`, `checkedProject`, `sessionFolderProblem` (host fs / path
checks: the port takes their answers), `deps.noFolder` (host flags + the neutral folder path), `randomUUID`, `Date`,
`saveHead`, `changed`, `snapshot`, the `reserved` map, `relocateSessionTo`, `applyScheduledRelocation`, the
`WireError` texts (the host maps codes to them). The brief's `project_after(code, arg: str, ...)` lost the `arg` text:
the decision does not read it; the code 0 tells the host to use its own `request.projectId`.

Files: `hand/relocate.rs` (hand Rust, written first), `root.pruv` (the port, same functions in the same order),
`harness.rs` (cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

Codes: `plan_code` 0 ok, 1 busy terminal, 2 busy delegation, 3 busy apply, 4 busy restore, 5 worktree, 6 projectPath
required, 7 `validateWorkspace` threw, 8 same folder, 9 `expectFrom` changed, 10 undo mismatch, 11 outside the workspace
and every project, 12 `checkedProject(target)` threw, 13 unknown `projectId`. `project_after` 0 the request's
`projectId`, 1 none (undefined), 2 the found project, 3 the current one.

| Entry | Host passes | Returns |
|---|---|---|
| `relocatable(has_workspace, restart_required, active, preparing, no_folder, folder_code)` | `folder_code` = `checkedProject(projectPath)` 0 ok / 1 threw a folder problem / 2 threw something else | `sessionRelocatable` |
| `busy_reason(present, term_state, any_running, has_run, main_applying, any_lock, any_scheduled, hold_admin, hold_within)` | `term_state` 0 undefined / 1 `ended` / 2 other; per write hold `hold_admin` 0/1 and `hold_within` bit 1 `within(key, pp)`, bit 2 `within(pp, key)` | 0..4 |
| `plan_code(<busy args>, has_worktree, sess_no_folder, folder_code, req_no_folder, has_path, path_is_no_folder, target_ok, target, project_path, has_expect, expect_from, has_undo, undo_of, has_last, last_id, last_to, last_from, last_from_no_folder, root_within, policy_found, checked_code, arg_kind, arg_known)` | `target` = the neutral folder path or `validateWorkspace`'s result; `arg_kind` 0 undefined / 1 null / 2 string | 0..13 |
| `plan_no_folder(req_no_folder, has_path, path_is_no_folder)` | | the plan's / record's `noFolder` |
| `undo_matches(has_last, last_id, undo_of, project_path, last_to, target, last_from, no_folder, last_from_no_folder)` | | the undoOf check of line 133 passes |
| `project_after(has_arg, arg_is_null, found, found_id, current_present, current)` | `found` = `policyProject({projectPath: target})` | 0..3 |
| `dispatched(turn_ids: Vec<String>, pending: [i64], id: str)` | `id` empty for undefined / `''` | `dispatchedTurn` |
| `relocations_keep(n)` | `n` old relocations | the first old record kept (the new one is always kept) |
| `after_turn(n_turns)` | | the `afterTurnId` turn index, -1 none |

Contracts pin the code ranges, `!present ⇒ 0`, a live terminal ⇒ 1, the delegation / apply / hold codes when the
earlier checks are clear, `plan_code == 0 ⇒` the worktree, path, outside, checked, project and undo conditions,
`== 6 / 12 / 13 ⇒` their causes, the `project_after` cases, empty id / no turns / all pending ⇒ not dispatched, and
the keep count (`n + 1 - keep == min(n + 1, 20)`).

## Intent / bug / accident

No row edits the spec: `spec_relocation.ts` is the TS text, and the judge requires ts == spec on every case.

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `dispatchedTurn` with `turnId` `''` is false even when a turn has id `''` | same (empty `id` → false) | intent (falsy id = no turn) |
| KD-2 | `turns.find` takes the first turn with the id | same (first match) | accident, kept (turn ids are unique uuids in Lair) |
| KD-3 | `folderLocked` treats a non-folder error from `checkedProject` as not locked, so a worktree session is refused | same (`folder_code` 2) | intent (comment at :80) |
| KD-4 | the same-folder check (:126) runs before `expectFrom` / `undoOf` / outside | same order | intent (the docstring order) |
| KD-5 | an undo to the old shared no-folder path is accepted when the target is a neutral folder | `last_from_no_folder` | intent (comment at :130) |
| KD-6 | `checkedProject(target)` throws its own error (not a WireError) | code 12 | intent (host rethrows) |

## How to run

```
python3 bench/l3/relocate/run.py                    # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 38275d93)
python3 bench/l3/relocate/run.py --only cases       # or mutants / perf
python3 bench/l3/relocate/run.py --random 4000      # random cases on top of the edge set (default)
python3 bench/l3/relocate/run.py --lair-copy DIR    # DIR/src/backend/session-relocation.ts as it is at 38275d93
```

PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/relocate/run.py --only cases --lair-copy
<copy>'` with the copy inside the worktree (untracked, carried by linuxrun); exit 90–93 = no lane, run on the Mac. The
compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`. `run.py` checks lines 9–168 of the Lair file
against a pinned sha256, writes them after a preamble standing in for the imports (types, `randomUUID`, `wire` /
`WireError`, `policyProject`, `wireReason`, `sessionFolderProblem`, `validateWorkspace`, `within`; the case tables come
through `globalThis.__case`), exports `planMove` / `commitMove` / `folderLocked`, and adds `undoRefused` whose body is
the exact condition of line 133. The judge runs `commitMove` on every accepted plan and checks `saveHead` and the live
session agree, `changed()` runs once, the kept relocations are the old tail plus the new record, and the saved
`projectId` is `projectAfterMove`'s.

## Results (2026-12-05, release pruvc from e55)

- Cases: 4071 (71 edge + 4000 random, seed 1), every plan code 0..13 hit (52 to 553 each). rs/rust 0 and rs/llvm 0
  unexplained differences, hand and Pruv (PC Linux lane).
- Mutants: 13/13 killed (7 rejected by `ensures`, 6 detected by cases). `if found {` alone in `project_after` is an
  equivalent mutant at the string level (found id == current id) and is not in the list.
- Structure vs hand: 0 (same functions, same order, same branches).

Perf (smoke, loaded; Mac, load average ~10; median of 9 alternating rounds, ratio = Pruv / hand, allocs 0 both):

| Cell | rs/rust | rs/llvm |
|---|---|---|
| `plan_code` M (1,000 calls, 64 admin holds each) | 0.853 | 0.971 |
| `plan_code` L (100,000 calls) | 0.891 | 0.971 |
| `dispatched` L (10,000 turns, 100 queries) | 1.004 | 1.003 |

All under 1.5x: smoke only, counted in REMEAS-n. The `string_eq` pick loop of LMAPBZ-P1 did not show on rs/llvm here.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.4-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | plan M n=1000 | 0.903 (0.895-0.921) | at or under hand |
| rs/rust | plan L n=100000 | 0.950 (0.946-0.978) | at or under hand |
| rs/rust | disp L n=10000 | 1.011 (0.989-1.029) | noise band (over median) |
| rs/llvm | plan M n=1000 | 0.849 (0.832-0.860) | at or under hand |
| rs/llvm | plan L n=100000 | 0.940 (0.930-0.954) | at or under hand |
| rs/llvm | disp L n=10000 | 1.006 (0.960-1.049) | noise band (over median) |
