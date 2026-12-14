# Run end

Shadow port of Lair `src/backend/run-end.ts` at **83dad069e**. All fifteen
exports that implement decisions or mutations run on both Pruv backends.
The two hold constants are used by the constructors and matching predicates.
No product code is linked into Lair.

## Reproduce

From this directory, with Node (tested on 26.4), Python 3, rustc, LLVM 22
clang, a release pruvc and a local Lair checkout containing the pin, run

```sh
PRUVC=/absolute/path/to/pruvc LAIR_REPO=/absolute/path/to/lair python3 run.py --smoke
```

Omit `--smoke` for correctness only. Defaults are the checkout's
`pruvc-rs/target/release/pruvc` and `~/Projects/lair`. Set CLANG to select
another compatible clang. The runner archives the pinned sources into a
temporary directory under ignored work/, then removes that directory.
It verifies root.pruv alone and with judge.pruv using normal `--emit rs`
and `--also-llvm`, compiles the hand and generated Rust and links LLVM
with its Rust bindings and the Pruv runtime. No Cargo build is needed.

Expect **1,000 rows per lane**, each compared by SHA-256 to the TS row.
The newline-terminated stream hash for TS, hand, rust and llvm is
`aaf462eb454d28de35e6bea15d6a73da0b027cf333b157965acfd4e3aabc66d7`.

| Cases | Inputs |
| ---: | --- |
| 4 | Full records, absent queue, empty queue, full waiting item |
| 338 | 13 × 13 sender pairs in both stable orders, delivery head, receipts |
| 26 | Single-item boundaries at either end, delivery, time, budgets and authors |
| 32 | Every combination of five waiting reasons with mixed batch IDs |
| 20 | UTF-16 lengths around 50,000, empty texts, 16-file limit and repeated IDs |
| 194 | Legacy text and wire precedence, held origins and delivery presence, recovery cancellation and plans |
| 72 | Origin links, missing IDs, duplicate IDs, cycles and steering at both ends |
| 100 | Five statuses, waiting and pending plan flags, Markdown, Korean, empty, long and surrogate boundaries |
| 30 | Final vs latest note blocks, progress, missing and empty details |
| 168 | Error variants, explicit causes, local context overflow, output exclusions, redaction |
| 16 | Mixed old records, attachment replacement, unknown wire key, note priority and a 64-link chain |

## Boundary and data

* The full fixture extends restartblockers, delegationusage and sessionsummary.
  The oracle checks presence of direct Session, Turn, QueuedRequest, Steer,
  RequestSourceFields, PendingRecovery and TurnRecovery fields against the
  pinned interfaces. Optional fields in older records may be absent. These
  are synthetic in-memory records, including unusual combinations, without
  any store migration, provider access or real account data.
* The TS oracle loads the pin's run-end functions and their relevant imports.
  The two logic modules have separate scopes because each defines a scan.
  Node's strip-only loader needs EngineFailure parameter properties expanded
  to assignments. The wire-work dictionary covers the tested translations.
  Unknown keys fall back to the original message.
* The large imported parsers are inputs shared by both implementations.
  The oracle provides splitReply(reply), the block fields of
  splitReply(redactProviderKeys(detail ?? title)) for each activity, the
  body, note texts and last progress of turnDisplay(turn, false), and the
  two translations from wireReason. Only the external parse, narration and
  dictionary results are supplied. Pruv performs note selection, display
  joining, first-line Markdown cleanup, clipping, message and argument
  redaction, error and notice selection. The first-line and key masking
  helpers follow restartblockers and keyredact. The JS Error projection is
  a kind enum with message, failure, cause and optional validated wire data.
  Numeric arguments keep their decimal tokens and type tag. Waiting
  refusals are returned and compared as WireError values.
* Missing lists decode as empty. Delivery presence on turns and queue
  entries distinguishes [] from absence. Steering uses delivery length.
  Missing text used solely for truthiness is empty. Dates are stored ISO
  strings. JS strings are valid Unicode, with UTF-16 units counted for
  clipping and batching. Unpaired surrogates are outside this UTF-8 model.
  Uninspected fields forwarded by the spec use opaque JSON. The batch
  retains row indices into the original queue. Files keep the first slot
  and the last payload for each ID. Absent output flags and receipt lists
  project to false and empty. All changed fields are observed, including
  the complete projected sessions after hold, cancellation with plan
  supersession and independent release.
* The judge builds a borrowed set from running IDs and moves owned progress arguments.
  The Rust harness clones test snapshots, calls the mutable entries and serializes their results. Product
  split is **983 Pruv lines, 0 trusted host lines**. Test-only code is
  37 Pruv lines plus the 267-line Rust harness. No trusted Rust decisions.
* Proof bounds are one million queue entries, turns, running IDs, selected
  indices and files per item. Key masking inputs and results, notice
  display text, reasons and string arguments must fit 1 GiB. The queue
  limit still admits a single oversized first item as in Lair.

## Structure against hand Rust

Zero denotes the same source types, borrowing or moves, traversal and
allocation sites. Rust iterator forms count as their loop equivalents.
Entry checks, proof casts and ABI marshalling are excluded. The table
separates local structure from export limitations.

| Pruv functions | Hand structure | Local diff |
| --- | --- | --- |
| present, is, equal_text, equal_count | Option tests and equality on borrowed payloads or scalars | 0 |
| space_at, space_before, trim_lo, trim_hi, trimmed | JS whitespace byte scans and a borrowed range | 0 |
| md_prefix, stripped, cut | Prefix scan, slice, scalar iteration with UTF-16 budget | 0 |
| first_line | Mask once, split and trim, remove bold markers, append clipped bytes | 0 |
| redacted, push_span, index_of | Static mark, moved builder, borrowed search | 0 |
| failure_table, occurrence_runs, form_runs | Prefix table, merged KMP matches and moved accumulator | 0 |
| runs_of, redact_provider_keys | Two form scans, moved run list and owned result | 0 |
| merge_run_lists, replace_runs | Two-way merge and one reserved output builder | 0 |
| wire, arg, one_arg, hold, recovery_hold, failed_hold, stopped_hold, queue_hold_after | Owned text and key, no arguments or one push | 0 |
| queued_only_after_end | One short-circuit scan, no pending vector | 0 |
| matches_hold, release_hold_text, hold_for_recovery | Prefer wire keys, mutate matching entries in one pass | 0 |
| cancel_recovery_in, supersede_pending_plans | Take optional recovery, first match, release and in-place plan scan | 0 |
| same_sent_from, same_budget_ref | Compare borrowed variants and identity fields | 0 |
| take_queue_batch | One or two stable passes, first user index, UTF-16/file totals, one index vector | 0 |
| copy_file, copy_text, copy_sender | Clone only payloads retained by the result | 0 |
| queued_turn_spec | Move batch and receipts, one pass with file-slot map, output vector and joined text | 0, G5 export |
| human_steer, next_id, find_turn, classify, auto_origin | Borrowed IDs, seen set, bounded chain, reverse lookup and two steer scans | 0 |
| refusal, waiting_send_refusal | Ordered branches, owned WireError, admin builder and argument | 0 |
| display_text, failed_notice_i18n, turn_end_notice | One display builder, borrowed inputs, owned lines and wire arguments | 0 |
| has_blocks, note_source | Borrowed block checks and nullish detail choice | 0 |
| with_note_blocks | Consume final parse, scan backwards and clone only winning blocks | 0 |
| contains_ci, local_overflow | ASCII case-insensitive byte windows, literal alternatives, no allocation | 0 |
| set_progress | Move text and optional wire into the turn | 0 internally. A direct export still rejects `take msg: Option<Wire>` on both backends. The judge moves both arguments from Progress. |
| masked_wire, settle_turn_failure | Enum dispatch, one argument vector, masked message and in-place updates | 0 |

### Reproducing the entry gaps and slice checks

Run from this folder with an absolute PRUVC and work/ present. G5 includes its LLVM diagnostic and succeeds on the Rust backend. G1 through G4 compile on both backends.

```sh
mkdir -p work
for file in gaps/*.pruv; do
  "$PRUVC" "$file" --emit ll -o work/probe.ll
done
```

| ID | Repro | Status |
| --- | --- | --- |
| SHADOW-RUNEND-G1 | gaps/inout.pruv | Closed. The harness mutates Session and Turn directly on both backends. |
| SHADOW-RUNEND-G2 | gaps/strings.pruv | Closed. The form scans, redaction and attention judge borrow `&[String]`. |
| SHADOW-RUNEND-G3 | gaps/runs.pruv | Closed. Merge and replacement borrow `&[Run]`. |
| SHADOW-RUNEND-G4 | gaps/activity.pruv | Closed. Block selection borrows `&[Activity]`, including nested owned fields. |
| SHADOW-RUNEND-G5 | gaps/optional.pruv | LLVM direct return of Option of a record with Vec of usize. The judge observes the same result inside Selection. |

## Smoke, loaded

Mac, ten alternating pairs per backend, 5,000 calls per sample on the
first populated fixture. Median paired time divided by hand time. Only
local and transitive zero-diff product paths were sampled. **Bold** marks
ratios at least 1.5. No end-to-end or isolated kernel claims.

| Entry | Rust | LLVM |
| --- | ---: | ---: |
| queue_hold_after | 0.873x | 1.106x |
| queued_only_after_end | **3.699x** | **22.774x** |
| take_queue_batch | **1.848x** | **7.301x** |

The waiting item has a continuation so batch selection stops at the first
match. The hand timestamp predicate scans three entries. Generated public
calls include nested input checks. For queued_only_after_end and
take_queue_batch the LLVM binding builds a mirror of the queue and
checks turn lengths without constructing the turns vector. Input decoding and output serialization are outside the
timed section. The smoke does not isolate individual overheads.
