# Approval responses

Shadow of Lair **83dad069e**, `src/backend/approval-respond.ts` and
`src/backend/approval-answer.ts`. Nothing here runs in the live app.

## Reproduce

From this folder, with a release pruvc, Rust, LLVM 22 clang, Python 3.9+
and Node with stripTypeScriptTypes:

```sh
PRUVC=/absolute/path/to/pruvc LAIR_REPO=/absolute/path/to/lair python3 run.py --smoke
```

Defaults are the checkout's `pruvc-rs/target/release/pruvc` and
`~/Projects/lair`. Set CLANG for a different compatible clang. Without
`--smoke` the runner only checks structure and correctness. It extracts
the pinned sources with git archive, runs the original TS functions with
imports replaced by the pinned dependencies and deterministic callbacks,
and verifies the product using `--emit rs --also-llvm`. It links the IR
with the Pruv runtime. Intermediate files stay under ignored `work/`.

Expected TS, hand Rust, generated Rust and LLVM: **668 rows** each.
SHA-256 over the canonical UTF-8 JSON lines, including each final LF:
`86726b44988da1cf8dceed3cefe02c970cfab31ac25624862b582785dc5bb711`.
The runner also compares SHA-256 per case. It checks 647 direct turn
copies, 261 attempted saves (237 committed and 24 failed), nine adopted
origins and 44 elicitation callbacks. The remaining outcomes include
idempotent snapshots and all sixteen locally constructed wire errors.

## Contract

* The product borrows the session, request, answer document and dependency
  results. A session lookup and the fill callback are logged in order.
  As with a preloaded DB row, the input turn is the value after fill.
  Two fixtures strip approvals before the TS call and restore them in fill.
  The app, browser, claim, plan stop, checked paths, clock, UUID and storage
  are deterministic. The judge uses no real projects, user data or services.
* The Rust representation of a session copy is an edit against the borrowed
  session: a turn index and owned clone, resulting full-policy flag, and
  optional replacement allow list. The selected approval stays in that
  turn. No need to clone unrelated turns. The edit records the attempted
  save even on failure. Only a committed edit changes live state. The oracle
  asserts that the entire live session equals the saved value on success or
  its initial value otherwise, that unrelated turns are shared, and that
  the original plan object survives. The port carries plan data opaquely
  and does not model JS reference identity.
* The snapshot result is a callback token plus the optional adoption mark.
  The release decision is absent unless the engine was notified. The log
  carries the callback names and relevant IDs, paths, scope or fault.
  Elicitation is delegated and its effective AI attribution is observed.
  Error output includes optional code, key, Error.message, Korean and
  English text. Progress includes its fallback, wire and both renderings.
* The generator includes all nine kinds, three decisions, four statuses,
  retry conflicts, multiple turns and pending siblings, missing records,
  old optional fields, invalid answers, UTF-16 limits, emoji, Korean,
  empty, multiline and long strings. The full fixture extends
  `../restartblockers/generator.mjs`. The oracle checks direct interface
  fields for Session, Turn, Approval and RespondApprovalRequest against the
  archive. Missing and explicit undefined are equivalent for the tested
  TS reads. Presence of an empty device string still suppresses remember.
  Opaque payloads keep unmodified record data in JSON property order.
* The answer document uses the existing typed JSON node representation.
  Object fields preserve insertion order. Retry equality assumes unique
  string keys, with no locale-equivalent distinct spellings. As documented
  by approvalshape, exact-key comparison can differ from stable localeCompare
  on reordered normalization-equivalent keys. Invalid shapes are rejected
  for new accepted answers. Nonempty arrays and strings on retries are not
  coerced to numeric-key records. Inputs are Unicode scalar strings and
  timestamps are ISO strings. The allow list must have fewer than 2^30 rows.
* Product split: **665 Pruv lines, zero trusted Rust lines**. The Rust
  harness only handles typed I/O, independent copy probes and timing.
  The token codec is test-only. No host approval decisions or formatting.

## Reuse and shape

Function bodies copied unchanged from these pairs under `bench/l3/`:

- `approvalshape/root.pruv`, `approvalshape/hand.rs`: answer validation,
  equality, records and lookup helpers. These are the two-backend versions
  of `askshape/answers/root.pruv` and `askshape/hand/askshape.rs` operations.
  The older String-map answer lane is Rust-only.
- `cmdallows/root.pruv`, `cmdallows/hand/cmdallows.rs`: command key, lookup,
  add, copy and eviction. The tool and command are compared byte for byte.
- `runend/root.pruv`, `runend/hand.rs`: JS whitespace, trim, wire types and
  set_progress on the local Turn projection. Rust Clone derives on question
  and answer records support a single turn clone.

Zero means the same logical types, owned or borrowed values, loops and
allocation sites. Entry guards, proof conversions, iterator notation and
inlined option tests are excluded. The runner compares field layouts,
function inventory and loop counts. Ownership and allocation rows were
checked against source and emitted Rust.

| Pruv functions | Rust structure | Diff |
| --- | --- | --- |
| span, find, nonblank, short_text | Borrow nodes, validate spans, scan keys, whitespace and UTF-16 length | 0 |
| valid_answers, same_answers | Borrow questions and document or optional rows, one scan or nested exact key lookup | 0 |
| same_command_allow_key, find_command_allow | Borrow string keys, linear search | 0 |
| own, copy_allow, add_command_allow | Own text, build a fresh vector, update first match, drain oldest beyond cap | 0 |
| at_less | Borrow two timestamps. Inherited str_cmp versus explicit byte loop, no allocation | 1 inherited loop |
| space_at, space_before, trim_lo, trim_hi, trimmed | Byte checks and two directional scans into a borrowed range, both loops inline in hand trimmed | 0 |
| is, defined, has_sender, has_answers | Borrow option and test tag or text, inline Option predicates in hand | 0 |
| set_progress, progress | Move fallback and optional wire with an empty argument vector into the turn | 0 |
| message, not_found, command_denied, handoff_denied, plan_not_stoppable, no_cancel_or_content, other_choice, other_answer, answer_all, not_question, handoff_choice_only, already_handled, raise_kind, fixed, no_consent, answer_save_failed, save_failed | Four owned strings per error, no loop | 0 |
| handoff_agent, handoff_done, handoff_dropped, question_answered, question_skipped, allowed, declined | Literal progress pair and two owned translations | 0 |
| identifier, clipped | One fixed ASCII scan or one scalar scan with a UTF-16 budget and one owned prefix | 0 |
| with_ai_answerer, stamp_answered | Borrow envelope, own effective AI pair, move it and copy only accepted stamp fields | 0 |
| adoptable, adopt_answer_origin, mark_origin_adopted | Borrow claim, compare human origins, clone eligible sender once, set flag on success | 0 |
| copy_approval_turn | One deep clone of the borrowed turn | 0 |
| answer_map, same_submitted | One reserved vector, copy string entries once, check malformed retries before equality | 0 |
| call, fail, snapshot | Append owned name and argument, move error or own result token | 0 |
| answered | Scan pending siblings once, set status and select progress | 0 |
| stage | Borrow live turn, edit cloned approval by index, optional allow list, move edit to outcome before save | 0 |
| handle | Borrow selected approval, ordered short circuits, move author to callback or stage | 0 |
| respond | Two first-match scans over borrowed vectors, one owned outcome | 0 |

Smoke timing uses five accepted paths, excluding eviction so every timed
function has zero structural differences. Each sample runs 500 iterations
over the decoded cases including destruction and entry/binding costs.
Ten alternating pairs per backend report the median backend/hand ratio.
Only ratios of at least 1.5x are flagged. This is a loaded-machine smoke,
not an end-to-end or release performance gate.

On the development Mac (smoke, loaded), the paired medians were 1.060x
for generated Rust and 1.243x for LLVM. Neither reached the flag threshold.
