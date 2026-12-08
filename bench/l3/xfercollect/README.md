# LMAP-TX — conversation transfer, collect and preview (Lair `transfer/sessions.ts` front part, `transfer/pane-sets.ts` front part)

Lair commit `5144fa1c7` (`src/` is byte-identical to `813f560de`). From `src/backend/transfer/sessions.ts`: the pick parts of
`transferSessionDeps` (`childIndex`), `collectSessions` (visit / place order, `parentAt < index`, finished-turn filter, delegation
filter, delegation-text rows, attachment verdicts), `localOf`, `unreceived`, `previewSessions` (state / default choice / choices,
project target). From `src/backend/transfer/pane-sets.ts`: `collectPaneSets` (the session picks), `previewPaneSets` (room, pane counts,
over-limit). The apply and undo half is LMAP-TY (`bench/l3/xferapply`).

Copied unchanged from `bench/l3/xferpkg` (with its private fn `id_byte`): `safe_id(id) -> bool` (`ID` / `safeId`; the host throws
`transfer-invalid-id`). `plainFileName` is **not** copied: the host passes `sent_plain` per attachment (as the brief allows),
because `sent` itself (`transferFileName`) is a host fact. `copyTitle` is not ported either (only the preview row carries it).

## Entries (`hand/xfercollect.rs`, `root.pruv`, same functions in the same order)

| Entry | Lair | Result |
|---|---|---|
| `safe_id(id)` | `ID.test` | `bool` |
| `collect_order(&[SRow], picked, with_children)` | `visit` + `place` + `parentAt` of `collectSessions` (`childIndex` only for non-temporary rows) | `Order { rows: Vec<Placed { row, parent_at }>, missing: Option<CollectBad> }` |
| `session_content(busy, &[TurnS], &[DelS])` | FINISHED turn filter, delegation filter, `excluded` running / empty | `Kept { turns, delegations, excluded }` (row indices) |
| `text_rows(&[DText])` | delegation-text rows (result, partialResult or task present) | `Vec<usize>` |
| `attachments(session_id, &[Att])` | copy-mode verdicts: `ID`, `plainFileName`, name length 255, no `/`, same sent name per attachment id, blob listed or on disk | `Vec<AttOut { kind: Skip/Reference/Carry, new_file }>` |
| `local_of(&[LocalRow])` | `localOf` (first live non-temporary origin) | `Option<usize>` |
| `unreceived(received, present, derived, turn_ids)` | `unreceived` (the host passes the derived ids) | `Vec<usize>` |
| `preview_pick(turns, local_found, same_updated, new_turns)` | the state / defaultChoice / choices of one preview row | `PickFlat` (flat `can_*` bools: a `Vec<enum>` record field is rejected, tx4b) |
| `project_target(source_project, &[ProjN])` | exact project name match for the first session | `Option<usize>` |
| `pane_sessions(&[Pane])` | `collectPaneSets` session ids: first pane of each distinct id that passes `ID` and is known, over plain panes | `Vec<usize>` |
| `set_items(current, &[SetPanes], carried)` | `previewPaneSets` set rows | `Vec<SetItem { pane_count, session_panes, over_limit }>` |

Not ported (host): `createHash` (`derivedId`), `existsSync` / `join` (`on_disk` per attachment), `store.withDetails`,
`readDelegationText` / `readDelegationTask`, `transfer.origins` / `receivedTurns`, `transferTurn` / `transferDelegation`,
`transferFileName`, `JSON.stringify` byte lengths (the host adds them to the blob bytes), `structuredClone` of layouts, `read(paneSets)`,
`copyTitle`, `Date.parse`. `name_units` is `name.length` (UTF-16 units) taken by the host. The host resolves selection ids to row
indices (a missing id is its throw) and parent ids to parent rows. Hand Rust walks bytes as `u8` / `usize`, never widened (LMAPHE-S1).

Order is iterative (a stack, children pushed last first, a row is marked when taken off): the recursion of `visit` / `place` in Lair
has no depth bound, the port needs none.

## Known differences

None. The judge runs the exact Lair blocks as the single column (spec column = TS column); throws are `ERR` (host throws:
missing session, unsafe id).

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/backend/transfer/{sessions.ts,schema.ts,pane-sets.ts}` at the pin; the copy is never committed).
`run.py` slices the blocks out of the three files, checks their sha256 and runs them under a preamble standing in for the imports.

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9]
```

Smoke cells: `collect_order` M (2000 sessions, 500 picked, with children) / L (20000 / 5000), `session_content` M (2000 turns, 500
delegations), `attachments` M (2000, ids shared), `unreceived` M (2000 turns), `set_items` M (9 sets × 200 panes); allocation count and
peak heap come from a counting allocator in `harness.rs`.
