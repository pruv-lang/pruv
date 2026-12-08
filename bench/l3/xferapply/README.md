# LMAP-TY — conversation transfer, apply and undo (Lair `transfer/sessions.ts` back part, `transfer/pane-sets.ts` back part)

Lair commit `5144fa1c7`. From `src/backend/transfer/sessions.ts`: `convert` (which references survive), `textsFor`, `tagColor` / `tagFor`,
`appendTo` (which delegations are carried), `applySessions` (routing, parent link, project target, error code), `createdTurns` +
`undoSessions` (grouping, blocked check, counts). From `src/backend/transfer/pane-sets.ts`: `remapped`, `applyPaneSets` (`localOf`, route,
outcome of a made set), `undoPaneSets`. The collect and preview half is LMAP-TX (`bench/l3/xfercollect`).

Copied unchanged from `bench/l3/convcolor`: `is_preset`, `is_legacy`, `is_lower_hex_digit`, `is_lower_hex_color` (private here; `tag_color`
calls them).

## Entries (`hand/xferapply.rs`, `root.pruv`, same functions in the same order)

| Entry | Lair | Result |
|---|---|---|
| `turn_maps(ids, &[TurnRef], picked)` | `convert`: `turnId()` for `planOf`, `reviseOf`, `autoContinue.of` | `Vec<TurnMap>` (index of the source turn each reference names; `drop_auto`) |
| `delegation_maps(turn_ids, del_ids, &[DelRef], picked)` | `convert`: delegations kept when their turn is a source turn; `deliveredTurnId`, `correctionDeliveredTurnId`, `retryOf`, `followupOf` | `Vec<DelMap>` |
| `id_refs(del_ids, ids)` | `convert`: `delegationId()` on `delivery.delegationIds` / `childIds` | `Vec<IdRef { known, at }>` |
| `texts_rows(text_ids, &[TextRef], included)` | `textsFor` | `Vec<TextOut { at, record }>` |
| `tag_color(&Option<String>)` | `tagColor` | `TagColor { Keep, Blue }` |
| `tag_name(name, max_units)` | `tagFor`: `trim()` + `slice(0, CONVERSATION_TAG_NAME_MAX)` over UTF-16 units | `Cut { none, start, end, split }` |
| `name_cut(name, max_units)` | `remapped`: `name.slice(0, PANE_SET_NAME_MAX)` | `Cut` |
| `pick_delegations(del_ids, del_turns, added, referenced, &[bool])` | `appendTo`: `added.has(turnId) \|\| referenced.has(id)`, not already present | `Vec<usize>` |
| `route(default, selected, has_source)` | `applySessions`: `selected.get(key) ?? defaultChoice`, skip, invalid choice | `Route` |
| `parent_pos(done, parent)` | `local.get(source.parentSourceId)` (the last applied source with that id) | `Option<usize>` |
| `project_check(target, ids)` | `'none'` or the first project with that id, else `transfer-missing-target` | `Target { ok, none, at }` |
| `error_code(code)` | the `errorCode` of a failed item | `ErrCode` |
| `undo_groups(is_turn, is_session, local_ids)` | `undoSessions`: the `/` cut, `transfer-invalid-undo`, `restored`, `touched.size` | `UndoPlan { bad, restored, sessions, groups, turns }` |
| `undo_blocked(groups, sessions, live_row, live_ids, created_row, created_ids)` | `undoSessions`: busy, or a turn the copy did not create | `bool` |
| `undo_sets(is_set, ids, present)` | `undoPaneSets`: every pane-set row, removed when still present | `Vec<USetRow>` |
| `link_local(sources, keys, has_local, skipped, has_existing)` | `applyPaneSets`: the `localOf` map (`entry.localId ?? existing`) | `Vec<Link>` per distinct bundle session |
| `remap_panes(&[Pane], sources)` | `remapped`: not an object kept, terminal blanked, `dest` dropped, `sessionId` replaced | `Vec<PaneOut>` |
| `pane_route(choice, has_source)` | `applyPaneSets`: a set is made when the choice is `create` and the bundle holds it | `bool` |
| `set_code(failed, overflow)` | `applyPaneSets`: `write-failed` / `limit` / made | `SetCode` |

Not ported (host): `derivedId` (sha256), `transferTurn` / `transferDelegation` (`structuredClone`), `join` of attachment paths, `stageFiles` /
`install` / `rmSync`, `createFrom`, `deps.*` and `store.*` writes, `JSON.parse` of the undo record (the host passes the created turn ids),
`JSON.stringify` of layouts, `randomUUID`, `Date.now`, `iso`, and the thrown errors. The host passes materialised rows and gets indices
back. Hand Rust walks bytes as `u8` / `usize`, never widened (LMAPHE-S1). A `Vec<enum>` param is rejected (`entry_signature`), so
`undo_blocked` and `link_local` take flat `Vec<bool>`.

## Known differences

None. The judge runs the exact Lair blocks as the single column (spec column = TS column). Stubs in the lair copy: `derivedId`
(`D|local|kind|id`), `createFrom` / `appendTo` of `applySessions` (planned outcomes), `unreceived`, `stageFiles`, `install`,
`randomUUID`. `drop_auto` is not visible in the TS output (the field is absent either way); the harness checks it against the
references it was given.

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/backend/transfer/{sessions.ts,pane-sets.ts}` at the pin; the copy is never committed). `run.py` slices the
blocks out of the two files, checks their sha256 and runs them under a preamble standing in for the imports (`--pin` prints the sums).

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9]
```

Smoke cells: `turn_maps` M (2000 turns, half the references foreign) / L (20000), `delegation_maps` M (2000), `apply_plan` M
(`route` + `parent_pos` over 2000 items), `undo_groups` M (5000 rows over 200 sessions), `remap_panes` M (9 sets × 200 panes); allocation
count and peak heap come from a counting allocator in `harness.rs`.
