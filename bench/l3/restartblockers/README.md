# Session restart blockers

Shadow of Lair `83dad069e`, `src/backend/restart-blockers.ts`. The oracle
runs all six exported functions and the actual delivery, steering,
first-line, redaction and language helpers extracted from that revision.

## Reproduce

Use Python 3.9+, Node with stripTypeScriptTypes, git, tar, rustc, LLVM 22
clang and a release pruvc. From the Pruv checkout run

```sh
python3 bench/l3/restartblockers/run.py --smoke
```

Omit --smoke for correctness alone. LAIR_REPO defaults to ~/Projects/lair,
PRUVC to the checkout's pruvc-rs/target/release/pruvc. CLANG overrides
the compiler for native IR. The runner archives only the pinned source
files, stages the product alone and then with judge.pruv, verifies each
with --emit rs --also-llvm and links the native bindings and runtime.
All intermediate results live in ignored work/ except the temporary
archive directory, removed after the oracle runs.

Expected **3,968 rows** in each of TS, hand Rust, Pruv Rust and Pruv LLVM.
Each row is checked by SHA-256. The SHA-256 of the complete stream is
`fe62e78c44bdef20a3a79de72ceff3f9c803fb43cc5830ecbc36a19ad9b10a30`.
Each row checks every write decision, all four ordered groups by input
index, notice text, the optional refreshed ask, save success and failure,
the prepared session and the session after settlement. A separate assertion
checks writeSettled(undefined) in every lane.

| Sessions | Coverage, each in Korean and English |
| ---: | --- |
| 6 | Full records, missing lists, empty lists, old interruptions, missing write and process details |
| 1,680 | Seven statuses, five modes, six queue routes, eight origin, delivery, correction and notice variants |
| 120 | Five turn states, four steer statuses and six routes including stuck and held |
| 24 | Write outcomes and unknown attempts across four statuses |
| 36 | Process state, release and delivery combinations |
| 105 | Markdown, JS whitespace, blank and long first lines, UTF-16 boundaries, overlapping synthetic forms, five result shapes |
| 9 | Known notices, parked IDs embedded in next, partial queue removal, text and attachment survival, restored results |
| 4 | Duplicate IDs, queued corrections, empty noticed list, mixed 64-item session and three turns |

## Boundary

The first fixture extends delegationusage's synthetic Session, Turn and
Delegation. The oracle checks direct fields against the pinned interfaces,
including DelegationWrite, DelegationAttempt, QueuedRequest, Steer and
RestartAsk, and request source fields. Unread data provides noise. Legacy
cases reflect the optional fields in store.ts, including absent restart
markers, cancellation, process evidence, steering and ask kind. This tests
the decision module on records in memory, including deliberately unusual
combinations. It does not load a store or validate migrations.

Both Rust and Pruv take the same typed projection. IDs index into the
original delegation vector through row positions, so equal IDs retain
distinct row identities. Waiting uses a borrowed-key slot map with first
insertion order and last replacement. The final queue pass uses the first
matching delegation, including a possible pending correction after initial
delivery. Its worst case is linear in delegation count per queued ID.
Settlement recomputes current notices and compacts both vectors in place.

Missing collections decode as empty. Queue delivery presence is retained
separately to distinguish field removal from an empty list. Ask metadata
and unchanged queue fields travel as opaque JSON. Task and mode default to
empty for older records. A write outcome is represented by presence,
attempts by their resultUnknown flags and attachments by their count.
No product decisions or text operations are performed in trusted code.
The harness encodes UTF-8 as hex and serializes the projected fields.

The storage boundary receives a cloned projection with the target ask
replaced. The caller supplies an existing turn ID. TestStore models
successful storage and an opaque error string. The TS save callback captures
the exact projected session compared with prepare_save. No disk write is
performed. The judge clones the session before calling the in-place
settlement function, matching the TS test setup. See G1 below.

The two supported instruction languages have complete tables. Language
selection is in label. The raw and escaped redaction sets are synthetic
inputs. The single-file trait program includes the relevant keyredact
routines, with its hand implementation imported from the sibling module.
The JS whitespace and prefix scans come from browserappr. The task cut
counts UTF-16 units and leaves a split pair out before the ellipsis. IDs
use the stored ASCII identifier domain. Unpaired surrogates are outside
UTF-8. The proof bounds are one million delegations and queued items each,
100,000 turns, 1,000 steers per turn and 10,000 IDs per delivery. Task and
redaction buffers must fit the keyredact 1 GiB limit.

## Structure against hand Rust

Zero denotes matching source data, borrows, traversal and allocation sites.
Counted loops include equivalent iterator forms. Entry checks, index proof
casts and LLVM binding conversions are outside the source comparison.
The slice differences below come from inspecting generated Rust signatures.

| Function | Shape | Local diff |
| --- | --- | --- |
| present, is, defined, missing | Borrowed string options or scalar option tests | 0 |
| write_settled, settled_write | Optional borrow, mode and outcome guards, short-circuit attempt scan | 0 |
| pending, undelivered, auto_queued, live, partial | Read-only predicates | 0 |
| group | Four borrowed membership tables and a scalar enum decision | 0 |
| wait_at, find_item | Replace or append one index, first-match search | 0 |
| restart_blockers | Four route sets, settled set, slot map and four index vectors. Queue, steer, item and queue passes | 0 |
| space_at, space_before, trim_lo, trim_hi, trimmed | Byte scans and a borrowed trim range | 0 |
| md_prefix, stripped, cut | Prefix scan, borrowed suffix, scalar scan with UTF-16 budget | 0 |
| redacted, push_span, index_of | Static mark, moved builder and borrowed byte search | 0 |
| failure_table, occurrence_runs | Reserved prefix table and merged KMP hits | 0 |
| merge_run_lists, replace_runs | Borrow run lists, two-way merge or one output buffer | G3 |
| form_runs | Move accumulator and merge nonempty hits | 0, calls G3 |
| runs_of, redact_provider_keys | Raw and escaped form loops, owned masked text | G2, calls G3 |
| first_line, label, append_line | Redaction, split, borrowed trims, bold replacement, append to one builder | 0, text path calls G2/G3 |
| lines, restart_notice_lines | Ordered index scans, borrowed membership and substring checks, one builder | 0, calls G2/G3 |
| ask_with_fresh_notices | Borrow known IDs, build one set, append next and copy metadata on a hit | G2, calls G3 |
| prepare_save, save_restart_ask | Clone session once, replace first matching ask, lend snapshot to store and forward error | 0 |
| notice_ids | Recompute groups, two borrowed sets, return IDs borrowed from noticed | 0 |
| keep, settle_queue | Stable read and write cursors, swap retained entries and drop tail | 0 |
| settle_restart_notices | Mutate matching delivery fields then compact queue | G1 export, G2 argument |

## Reproduce the gaps

From this folder with PRUVC absolute and work/ present, the following probes
are expected to fail for LLVM. The first and last succeed with --emit rs.

```sh
mkdir -p work
for name in inout strings runs; do
  "$PRUVC" "gaps/$name.pruv" --emit ll -o "work/$name.ll"
done
cat root.pruv gaps/settle.pruv > work/entry.pruv
"$PRUVC" work/entry.pruv --emit ll -o work/entry.ll
```

* SHADOW-RESTART-G1. LLVM rejects a public inout Session with nested
  owned elements. The internal mutator is verified and executed on both
  backends. The direct mutable host ABI remains unavailable.
* SHADOW-RESTART-G2. Explicit [String] parameters are rejected. The
  ordinary read Vec parameter becomes &Vec in generated Rust. The
  lifetime-bearing notice_ids does lower to a slice.
* SHADOW-RESTART-G3. Explicit [Run] parameters are rejected. Both
  redaction helpers borrow vectors without copying them.

## Smoke, loaded

Mac, ten alternating pairs per backend, 3,000 calls per sample on the
populated Korean fixture. Decoding is outside timing. Values are median
paired ratios to hand Rust, including public entry checks and binding
conversions. Only matching paths were timed. Bold marks ratios ≥1.5x.

| Entry | Rust | LLVM |
| --- | ---: | ---: |
| write_settled | **3.508x** | **51.082x** |
| restart_blockers | 1.090x | **1.615x** |
| prepare_save | 0.996x | 1.314x |

The first write has an outcome, so its hand predicate exits very early.
Generated Rust checks nested lengths and LLVM converts the optional
delegation. The LLVM session view collects temporary nested views. The
smoke does not isolate these costs or measure end-to-end restart latency.
