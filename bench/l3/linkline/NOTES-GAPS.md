## Step 0 redesign

- Pane/session selection and the key string become a host-supplied key kind classified by the selected key's actual prefix.
- The `slots` map lookup becomes a presence fact and optional incoming and shown records.
- Incoming source and prompt become CLI and prompt-presence facts. An empty prompt counts as present.
- Shown source, text and ticket become CLI, text and ticket truthiness facts. Ticket lifecycle stays in Lair.
- `shown.notes: string[]` becomes a count and a position in the parts sequence. The host splices the original arbitrary strings at the `Notes(count)` marker.
- `textOf(key)?.trim()` becomes a host-supplied empty-text fact.
- `holdActive` takes the pane-ID comparison, showing-new flag and terminal flag. `line_plan` consumes its result.
- `newKey` and `isNewKey` become borrowed-string entries for prefix construction and byte comparison.
- `composerText` and `parts.join(' ')` stay in the host. Part enums select localization keys.
- Action labels, titles and run closures become action enums. The host renders the labels and dispatches replace, discard, close and folder selection.
- `queueMicrotask` becomes a `close_shown` request. The host queues it and rechecks shown identity and draft emptiness at execution time.
- The pane/key/sequence line ID, DOM and `scheduleRender` stay in the host.

## Intent, bugs and incidental behavior

- Intent. Incoming takes precedence over shown, empty drafts request deferred closure, and folder hold adds trailing text and a leading action.
- Bugs. No source bugs identified in the judged decisions.
- Incidental behavior. The composite line ID and translation joining are host details. A session key beginning with `new:` uses the New classification because Lair tests the selected key's prefix.
- Known representation difference. A deferred-close request can be returned with empty parts and actions. The host renders no line for that plan, matching Lair's null line plus queued closure. The Node fake drains the queue with the snapshot unchanged. The timing and invalidation of stale snapshots belong to the host.
- Judged domain. All 6,000 fact combinations cover key kind, terminal, slot presence, draft emptiness, hold, incoming variants and shown variants with note counts 0, 1 and 2. Irrelevant dimensions remain in the matrix, including hold input when there is no key. Key strings cover valid UTF-8 up to 1 MiB. The oracle treats note strings as opaque tagged inputs and checks their count and placement.

## Proposed gap rows

| ID | Scope and cases | Gap |
|---|---|---|
| LMAPRG-G1 | rs/rust and rs/llvm, borrowed slot input shape unported for 6,000 plan cases | `ref SlotFacts` returns `type/borrow_signature`. Passing `SlotFacts` by value preserves the nested `Option<Incoming>` and `Option<Shown>` on both backends. Borrowed entry records belong to GAPFIX-6. The older LMAPQL-G2 nested-Option rejection does not reproduce for the by-value form. |
| LMAPRG-G2 | rs/rust and rs/llvm, vector result shape unported for the same 6,000 cases | `Vec<LineTextKind>` in a result record returns `type/foreign_owned_type`. The shared port returns ordered optional enum fields and a note count. The harness materializes the two vectors. Related to LMAPQL-G1/G7 and LGOWNOUT-L1, with enum collections in GAPFIX-7. |
| LMAPRG-G3 | rs/llvm, `usize` note-count fields unported for the same 6,000 cases | An optional result record and nested input record with `usize` note counts compile on rs/rust and return `codegen/small_int_unsupported` on rs/llvm. The shared Pruv boundary uses a bounded `i64` count and the harness converts it. Related to LMAPQL-G1 and the P11/GAPFIX-7 integer work. |

No decision cases are hand-only. Host-only map access, scheduling, microtask
revalidation, closures, tickets, DOM, localization and line formatting have
zero standalone benchmark cases.

## Verification and smoke

Both rs/rust and rs/llvm built and matched Node on 8,082 cases per
implementation (6,000 plans, 8 holds, 1,037 prefix checks and 1,037 key
constructions). All 11 rs/rust mutants were rejected by the verifier.

Linux smoke cells measure `line_plan` M (1,000,000 calls cycling all 6,000
states), and `is_new_key` and `hold_active` tiny (2,000,000 calls each,
LMAPJE-P1 / LMAPJP-P1). Plan measurements include materializing the host
vectors for the port, with input conversion outside the measured loop.
The runner alternates lane order across rounds. No performance measurements
were taken during the Mac run.
