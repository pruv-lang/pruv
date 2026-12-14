# Sidebar session order and summary rows

Shadow of Lair `078253dbb`, `src/backend/session-summary.ts` (SummaryParts,
sortedSessions, snapshotRows and sessionSummary) and the original
hasOpenQuestion from `src/backend/sub-sessions.ts`. Only synthetic data is used.

## Reproduce

From the Pruv checkout, with release pruvc, Python 3.9+, Node with
stripTypeScriptTypes (tested on 26), git, tar, rustc and LLVM 22 clang:

```sh
python3 bench/l3/sessionsummary/run.py --smoke
```

Omit --smoke for the differential test alone. Set PRUVC (default
pruvc-rs/target/release/pruvc), LAIR_REPO (default ~/Projects/lair) and
CLANG to override paths. The runner archives only the two pinned sources,
strips TS types, stages the shared lib/isotime.pruv in work/ and verifies
both backends with one --emit rs --also-llvm invocation. The LLVM executable
links the generated bindings and the compiler runtime. It does not build pruvc.

Expected TS, hand, Rust backend and LLVM backend: **279 snapshots, 606 visible
rows**, SHA-256 of the complete newline-delimited stream
`3e52f948ead820a13b560821317e3ec415b9a6696e01cf4aec7857eeccf1ea18`.
Each snapshot is independently hash-checked, including row order, all output
fields, optional nested records and null effective compact threshold.
The same hashes include 738 direct checks of the timed attention_marks entry,
including hidden sessions. There are no exemptions.

## Boundary and fixtures

* Entry contains a projected Session, Attention list, SummaryParts and the
  supplied canDeleteWithSchedule result. Queue entries carry their state and
  asynchronous questions their IDs. Missing collections decode as empty.
  Unexamined Branch and WireText values travel as opaque JSON strings.
  Marks and Activity are field groups flattened by the test serializer.
  Optional false, absent, empty string and zero remain distinct wherever
  the original output distinguishes them. No trusted product calls are used.
* TS reuses one Map and persistent Session objects across snapshots. Each
  sequence includes reuse=false, reuse=true and repeated reuse=true. Rust and
  Pruv keep no identity caches. They borrow the entries in Map order, omit
  hidden temporaries before sorting, use a stable pinned-first and newest-first
  sort, and own the resulting rows. Stable ties retain input order. This
  compares transported values, excluding object identity and freezing.
* The full fixture populates all direct Session, Turn and AttentionItem fields
  and inherited fields. Unread fields are synthetic noise, not a store
  validation suite. Other fixtures omit optional fields, include a missing
  last status, mutate schedule eligibility and non-time fields, change one
  or several keys, reorder/add/remove sessions and sort 129 tied-key inputs.
  Cases include empty, Korean, multibyte and long titles, hidden/shown
  temporaries, waiting versus held, simultaneous jobs, missing/closed/open
  questions, every attention kind, timestamp ties, invalid dates and offsets.
* updatedAt is canonical fixed-width UTC ISO text, so byte order agrees
  with localeCompare on this domain. Working starts use ISO text order.
  Outcome comparisons use the shared ISO parser (date only, or seconds
  with optional three-digit milliseconds and Z or ±HH:MM). Arbitrary
  locale collation and V8 legacy date formats are outside the comparison.

## Structure against hand Rust

Each zero covers source types, borrows, loops and allocation/copy sites
before generated entry checks and binding conversions. Proof-only checks
and equivalent inline Rust operations are included with their callers.

| Function | Comparison | Diff |
| --- | --- | --- |
| flag, count | Scalar to optional scalar, no allocation | 0 |
| present, pinned | Borrow option or session and test the value | 0 |
| copied, nonempty, when | Optional string clone, conditional in the latter two | 0 |
| compare | Two borrowed entries, compare pins then timestamps. Rust Ordering corresponds to Pruv's signed comparator result | G3 |
| has_open_question | Borrow session, check last turn and question list length | 0 |
| attention_marks | Borrow Entry, single pass with optional usize winner, parse each competing date once, copy only the winning timestamp | 0 |
| activity | Last turn plus one pass each over compactions and delegations. Copy status and final start once. Mutable optional borrowed start differs | G2 |
| folder_path, engine_name | Borrow session, one conditional path clone or one engine string | 0 |
| schedule, run_as, terminal_view | Borrow session, construct optional output records with copies of included strings | 0 |
| session_summary | Borrow Entry, one queue pass, own optional fields, move Marks and Activity | 0 locally, calls G2 |
| snapshot_rows (includes sortedSessions) | Filter to one vector of references, stable sort, preallocate output, map summaries in order | G1, calls G3 and G2 |

SHADOW-SUMM-G1: hand Rust takes &[Entry]. The verified entry borrows
&Vec<Entry>. SHADOW-SUMM-G2: hand Rust tracks Option<&str>. The verified
projection carries an explicit presence bit and borrowed text in Start.
SHADOW-SUMM-G3: sort callbacks require a signed i64 result. The generated
Rust adapter compares that result to zero to obtain Ordering.
No difference moves decisions into the harness. Exact target shapes
and diagnostics are in gaps/. Reproduce from this directory:

```sh
for f in gaps/*.pruv; do "$PRUVC" "$f" --emit ll -o work/probe.ll; done
```

## Smoke, loaded

Only attention_marks was timed. Ten alternating pairs per backend on a
loaded Mac, 20,000 calls per sample, fixture decoding outside timing.
Median paired Pruv / hand Rust was 1.040x (Rust) and **9.447x (LLVM)**.
Only LLVM exceeds 1.5x. The LLVM binding calls view_Entry and view_Session
on each invocation, including temporary vectors of nested views for data
the function never reads. The ratio includes that cost, which was not
isolated. This is neither a whole-snapshot timing nor a UI latency estimate.
