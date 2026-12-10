# LMAP-ABS — session folder move refusal order (Lair `session-relocation.ts`)

Lair commit `dc75b4738`, file `src/backend/session-relocation.ts`, lines 9-168 (the decision half). First ported as
LMAP-ED; re-pinned and re-shaped in LMAP-ABS (the judged lines kept their text and numbers).

| Piece | Lair file:line | Here |
|---|---|---|
| `sessionRelocatable` | `src/backend/session-relocation.ts:58` | `pub fn relocatable` |
| `projectAfterMove` | `:68` | `pub fn project_after -> ProjectAfter` (the host takes the string) |
| `dispatchedTurn` | `:75` | `pub fn dispatched(Vec<Turn>, str)` |
| `folderLocked` | `:81` | `fn folder_locked` |
| `sessionBusyReason` | `:87` | `pub fn busy_reason -> Option<Busy>` + `fn hold_hit` |
| `busyError` | `:98` | `Refusal::Busy(reason)` |
| `planMove` | `:114` | `pub fn plan_move -> Result<(), Refusal>` + `plan_no_folder`, `undo_matches` |
| `commitMove` (record half) | `:150` | `relocations_keep(n)` (the `slice(-20)` start), `after_turn(n_turns) -> Option<usize>`, the noFolder / projectId field results as `plan_no_folder` / `project_after` |

Not ported: `within`, `policyProject`, `validateWorkspace`, `checkedProject`, `sessionFolderProblem` (host fs / path
checks: the port takes their answers), `deps.noFolder` (host flags + the neutral folder path), `randomUUID`, `Date`,
`saveHead`, `changed`, `snapshot`, the `reserved` map, `relocateSessionTo`, `applyScheduledRelocation`, the
`WireError` texts (the host maps refusals to them).

Files: `hand/relocate.rs` (hand Rust, written first), `root.pruv` (the port: same types and functions in the same
order), `harness.rs` (cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Types

| Type | Variants / fields |
|---|---|
| `Busy` | `Terminal`, `Delegation`, `Apply`, `Restore` |
| `TermState` | `Ended`, `Live` (any state other than `ended`; no state is `None`) |
| `FolderCheck` | `Ok`, `FolderProblem`, `Other` (what `checkedProject` did) |
| `PathArg` | `Absent`, `NoFolder`, `Invalid` (`validateWorkspace` threw), `Valid` |
| `ProjectArg` | `Absent`, `Null`, `Known`, `Unknown` (the request's `projectId`) |
| `ProjectAfter` | `Request`, `Clear`, `Found`, `Current` |
| `Last` | `Missing`, `Move(id, to, from, from_no_folder)` (the last relocation record) |
| `Refusal` | `Busy(Busy)`, `Worktree`, `PathRequired`, `TargetInvalid`, `Same`, `Changed`, `UndoMismatch`, `Outside`, `Checked`, `NoProject` |
| `SessionState` | `present`, `term: Option<TermState>`, `any_running`, `has_run`, `main_applying`, `any_lock`, `any_scheduled` |
| `Hold` | `admin`, `key_holds_path` (`within(key, pp)`), `path_holds_key` (`within(pp, key)`) |
| `Turn` | `id`, `pending` |

## Entries

| Entry | Host passes | Returns |
|---|---|---|
| `relocatable(has_workspace, restart_required, active, preparing, no_folder, folder)` | `folder` = what `checkedProject(projectPath)` did | `sessionRelocatable` |
| `busy_reason(s: SessionState, holds: Vec<Hold>)` | one `Hold` per write hold | `Option<Busy>` |
| `plan_move(s, holds, has_worktree, sess_no_folder, folder, req_no_folder, path, target, project_path, expect_from: Option<String>, undo_of: Option<String>, last, root_within, policy_found, checked, project)` | `target` = the neutral folder path or `validateWorkspace`'s result; `checked` = what `checkedProject(target)` did | `Result<(), Refusal>` |
| `plan_no_folder(req_no_folder, path)` | | the plan's / record's `noFolder` |
| `undo_matches(last, undo_of, project_path, target, no_folder)` | | the undoOf check of line 133 passes |
| `project_after(project, found: Option<String>, current: Option<String>)` | `found` = the id `policyProject({projectPath: target})` found | `ProjectAfter` |
| `dispatched(turns: Vec<Turn>, id: str)` | `id` empty for undefined / `''` | `dispatchedTurn` |
| `relocations_keep(n: usize)` | `n` old relocations (`n < 2^30`) | the first old record kept (the new one is always kept) |
| `after_turn(n_turns: usize)` | | the `afterTurnId` turn index, `None` when there is no turn |

Contracts pin `!present ⇒ None`, a live terminal ⇒ `Terminal`, the delegation / apply / hold answers when the earlier
checks are clear, `plan_move` `Ok ⇒` the worktree, path, outside, checked, project and undo conditions,
`Err(PathRequired / Checked / NoProject) ⇒` their causes, the `project_after` rows, empty id / no turns / all pending
⇒ not dispatched, and the keep count (`n + 1 - keep == min(n + 1, 20)`).

## Intent / bug / accident

No row edits the spec: `spec_relocation.ts` is the TS text, and the judge requires ts == spec on every case.

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `dispatchedTurn` with `turnId` `''` is false even when a turn has id `''` | same (empty `id` → false) | intent (falsy id = no turn) |
| KD-2 | `turns.find` takes the first turn with the id | same (first match) | accident, kept (turn ids are unique uuids in Lair) |
| KD-3 | `folderLocked` treats a non-folder error from `checkedProject` as not locked, so a worktree session is refused | same (`FolderCheck::Other`) | intent (comment at :80) |
| KD-4 | the same-folder check (:126) runs before `expectFrom` / `undoOf` / outside | same order | intent (the docstring order) |
| KD-5 | an undo to the old shared no-folder path is accepted when the target is a neutral folder | `Last::Move` `from_no_folder` | intent (comment at :130) |
| KD-6 | `checkedProject(target)` throws its own error (not a WireError) | `Refusal::Checked` | intent (host rethrows) |

## How to run

```
python3 bench/l3/relocate/run.py                      # structure, cases, mutants, perf
python3 bench/l3/relocate/run.py --only structure     # or cases / mutants / perf
python3 bench/l3/relocate/run.py --only mutants --no-verify
python3 bench/l3/relocate/run.py --lair-copy DIR      # DIR/src/backend/session-relocation.ts at the pinned commit
```

The Lair checkout is `LAIR_REPO` (default `~/Projects/lair`); `run.py` reads the file with `git show` at
`LAIR_COMMIT`. On a machine without those git objects, run `python3 work/gapfix14c7/prep_lair_copy.py
bench/l3/relocate` and pass the copy with `--lair-copy`. The compiler is `PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`. `run.py` checks lines 9-168 against a pinned sha256, writes them after a preamble
standing in for the imports (types, `randomUUID`, `wire` / `WireError`, `policyProject`, `wireReason`,
`sessionFolderProblem`, `validateWorkspace`, `within`; the case tables come through `globalThis.__case`), exports
`planMove` / `commitMove` / `folderLocked`, and adds `undoRefused` with the condition cut out of line 133. The judge
runs `commitMove` on every accepted plan and checks `saveHead` and the live session agree, `changed()` runs once, the
kept relocations are the old tail plus the new record, and the saved `projectId` is `projectAfterMove`'s.

## Results (2026-12-11, LMAP-ABS, base main 6f27c1be)

- Cases: 4079 (79 fixed, of which 8 new + 4000 random, seed 1), every `Refusal` and `Ok` hit (52 to 553 each).
  rs/rust 0 and rs/llvm 0 unexplained differences, hand and Pruv (Mac).
- Mutants: 16/16 killed (10 rejected by the verifier, 6 detected by cases); with `--no-verify` all 16 detected by cases.
- Structure vs hand: 0 (11 types, 12 fns: signatures and per-fn loop / if / match / arm / `&&` / `||` / comparison
  counts).
- Language-forced shapes (same in hand and Pruv): `expect_from` / `undo_of` are `Option<String>` (`Option<str>` is
  refused, LMAPAAE-G1); `last` is a payload enum, not `Option<record>` (an `Option` of a record holding a `String` is
  refused as a param, work/lmapplan176 r1b).

Perf (smoke; PC Linux WSL, load 7.1, base main 6f27c1be; median of 9 alternating rounds, ratio = Pruv / hand; 0 allocs
and 0 peak heap on both lanes in every cell):

| Cell | rs/rust time | rs/rust max RSS | rs/llvm time | rs/llvm max RSS |
|---|---|---|---|---|
| `plan_move` M (1,000 calls, 64 admin holds each) | 1.012 | 1.000 | 1.086 | 1.000 |
| `plan_move` L (100,000 calls) | 0.987 | 1.001 | 1.058 | 1.000 |
| `dispatched` L (10,000 turns, 100 queries) | 1.185 | 1.000 | 1.037 | 1.000 |
| `busy_reason` tiny (1,000,000 calls, 0-2 holds) | 1.009 | 1.000 | 1.608 | 1.000 |

Every cell over 1.0x has a GAPS row (LMAPABS-P1..P8). Over 1.5x: rs/llvm `busy_reason` tiny — the binding packs
`SessionState` into 8 words, the entry rebuilds it, and `Option<Busy>` comes back through 2 out words (LMAPABS-P7).
rs/rust `dispatched`: the entry checks every element's id length before the body (LMAPABS-P2).

## History: perf of the LMAP-ED shape (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.4-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. Entry `plan_code` with i64 codes; not the current shape.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | plan M n=1000 | 0.903 (0.895-0.921) | at or under hand |
| rs/rust | plan L n=100000 | 0.950 (0.946-0.978) | at or under hand |
| rs/rust | disp L n=10000 | 1.011 (0.989-1.029) | noise band (over median) |
| rs/llvm | plan M n=1000 | 0.849 (0.832-0.860) | at or under hand |
| rs/llvm | plan L n=100000 | 0.940 (0.930-0.954) | at or under hand |
| rs/llvm | disp L n=10000 | 1.006 (0.960-1.049) | noise band (over median) |
