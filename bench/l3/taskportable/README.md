# Task portability

Pure planning functions for Lair's task transfer, pinned to commit `8bd72631`.
The oracle uses `src/backend/automation/task-transfer.ts` at that commit.
The host types live in `src/shared/schedules.ts` and `src/shared/task-actions.ts`
at the same revision.

| Lair piece | Port | Result |
| --- | --- | --- |
| `NEED_LABELS` names and `isNeedName` | `need_code`, private `need_name` | Exact name code, or -1 for an unknown name |
| `Needs.carry/add/list` | `needs_list` | First carried index or negative added code |
| `portableTrigger` | `portable_trigger` | Need mask and whether to use the linked task reference |
| `portableScript` | `script_mask` | Presence bits for URL, profile and trigger |
| `portableDefinition` | `portable_definition` | Retained key mask, need mask and same-chat projection flag |
| `definitionOf` | `definition_mask` | Optional field mask |
| `portableAction` | `portable_action` | Need mask and delivery shape (0 absent, 1 empty object, 2 prefix) |

Need masks use bits 0 through 4 for `projectPath`, `on.sessionId`,
`on.scheduleId`, `on.cwd` and `deliver.sessionId`, respectively.
Added needs use that order. A negative list entry encodes `-(code + 1)`.
Script mask bits 0 through 2 encode URL, profile and trigger.
Definition bits 0 through 10 encode effort, account, projectId, isolation,
precheck, local, script, stop, chat, notifyParent and precheckClear.

## Run

Use Python 3, Node 22.13+ (with `stripTypeScriptTypes`), `rustc`, Clang and
an existing Rust `pruvc` with its solver available. Set `PRUVC_RS` to the
compiler path. `RUSTC`, `CLANG` and `GIT` can override the tool paths.

```sh
cd bench/l3/taskportable
PRUVC_RS=/path/to/pruvc python3 run.py --smoke
PRUVC_RS=/path/to/pruvc python3 run.py --lair-copy /path/to/copy --only cases --random 300 --seed 42
```

The default reads the pinned file from `~/Projects/lair` (override with
`LAIR_REPO`). A standalone copy needs the pinned file at
`DIR/src/backend/automation/task-transfer.ts`. The judge checks each selected
source line by SHA-256, strips its types, and runs it with three host stubs.
Expected values come from returned keys, trigger references and the ordered
needs list, including the first carried label for unknown names. Composed
cases exercise definitions with scripts, triggers and chat together with
carried needs and delivery. `--random N` controls extra need-list cases.

By default the runner checks structure, compares all three implementations
against the judge and runs five mutants on each Pruv backend. Use
`--only judge|hand|cases|mutants|perf` to select a mode. Mutant outcomes
identify a verifier rejection or an oracle mismatch. `--smoke` adds
performance cells to the default run. The median across `--rounds N`
alternates hand and Pruv run order per cell. Ratios are Pruv/hand and
allocation counts include reallocations. The needs cell uses 2,000 names,
40 distinct names and added mask 21. The other two cells time scalar
trigger and definition-mask calls.

## Proof and representation

`needs_list` binds the static name first and looks it up through the private
`seen_name` helper, in both implementations. A direct
`set_contains::<ref str>(seen, name)` on the static-text local is refused by
the compiler (`static_text`: the local may only be read by borrowing, and the
catalog call is not accepted as such a borrow). The set holds borrowed strings
throughout.

HashSet membership is not carried across a loop (LMAPDT-G2): the verifier
cannot prove that the first insert succeeds or that a lookup in a still empty
set fails. The code has no extra branch to work around this. So there is no
contract for "the first carried index is emitted" or for the exact number of
added needs on empty input; `needs_list` contracts only bound the result
length and the entry range, and would also hold for an empty result. Full
deduplication, ordering and these boundary values are checked by the oracle
cases and the `drop_dedupe` and `swap_added_order` mutants.
The length precondition leaves room for five appended entries within the
Pruv vector limit of `1099511627776`.

Rust/Pruv strings cannot represent lone UTF-16 surrogates in need names.
The trigger source precondition admits the four defined sources only.
The host validates types and handles non-string values. It must supply
the TypeScript presence and truthiness flags, and treat a falsey linked ID
as missing. A present empty prefix, session ID or cwd still sets its
presence flag. Empty schedule IDs do not cause link lookup.

## Host responsibilities

Use the plans to construct records, preserve unaffected fields, write an
empty `projectPath`, strip extra fields from same-chat objects, and apply
trigger and delivery shapes. Resolve link IDs and sanitize URLs with
`withoutUserinfo`. Rebuild labels using the local wire functions for known
names and the first carried label for unknown names. Export/import
orchestration, ID generation, timestamps, validation and errors stay with
the host.
