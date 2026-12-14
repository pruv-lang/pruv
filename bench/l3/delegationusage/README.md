# Delegation and session usage

Shadow of Lair `83dad069e`, `src/backend/delegation/usage.ts`. The pinned
oracle also executes copiedTurn, RUNNING, attemptLive and attemptAccount
from their original sources. No service calls or user data.

## Run

With a Pruv checkout, release pruvc, Python 3.9+, Node with
stripTypeScriptTypes, git, tar, rustc and LLVM 22 clang:

```sh
python3 bench/l3/delegationusage/run.py --smoke
```

Set LAIR_REPO (default ~/Projects/lair), PRUVC (default
pruvc-rs/target/release/pruvc in this checkout) and CLANG as needed.
Omit --smoke to skip timings. The runner extracts just the pinned files
with git archive. It stages root.pruv first alone and then with the judge
appended in ignored work/, verifying both with --emit rs --also-llvm.
The generator imports the synthetic Session and Turn from sessionsummary.
The first case checks fields against the archived interface declarations.
Unrelated fields provide noise. The typed projection carries only fields
read by usage.ts. Absent lists become empty. Object presence for
copiedFrom/imported is a boolean. Only Usage records with numeric input
and output are in scope, as declared in the stored type. Cache reads may
be null or absent and writes may be absent.

Expected 620 session rows, SHA-256
`bf63d3d5761a3cff8d98229f051ed6dadcbd8d7660857027c9dda26cb40c0ba7`.
The judge checks a hash per row and prints the aggregate. It compares
binary64 bits, UTF-8 hex, optional values and row order. Count zero denotes
absent summaries, and empty delegation groups denote absent lists.
Per-turn results use a fresh accumulator. Canceled rows are tested both
as a replacement seed and as a separate additive merge. Each delegation
also checks its own total, nullable detail and every attempt's account.

| Cases | Coverage |
| ---: | --- |
| 3 | Populated records, empty session and missing legacy fields |
| 64 | Turn status, dispatch, interruption, copied and imported records, absent and empty engine |
| 56 | Null, missing, zero and large usage, missing cache fields, cost rounding and duplicate seeds |
| 100 | All modes, statuses, previous executions and running jobs |
| 216 | Write status, worker start, evidence, handoffs, account inheritance and defaults |
| 50 | Summary creation, reuse, new work and ordinary compactions |
| 3 | Empty IDs, account collisions, renamed accounts, long Korean and multibyte strings |
| 128 | Mixed sessions of 24 delegations and 24 turns each |

## Scope of the comparison

SHADOW-USAGE-G1 blocks **usage_of** in Pruv. The hand Rust lane calls it
on the raw session. Both Pruv lanes run the actual producer on the raw
delegations for delegation_usage_total and delegation_row_usage. They
also test the group consumer independently. For that test only,
oracle.mjs records the arguments passed to the pinned usageExecutions
callback. judge.pruv feeds those events to Groups.visit and calls finish.
Before replay, each Pruv lane re-runs usage_executions on the raw records
with a test-only Trace visitor. It checks a rolling 64-bit hash against the
TS stream in order, including engine, role, effective account ID and name,
all usage fields and cost bits. The trace contains no totals or grouping
decisions. This tests grouping,
order, direct rows, summary usage and compaction count, but does not prove
the complete producer-to-groups call in Pruv. No trusted product Rust.

Reproduce from this directory with PRUVC set to an absolute path:

```sh
mkdir -p work
"$PRUVC" gaps/visitor.pruv --emit rs -o work/gap.rs
cat root.pruv gaps/usage_of.pruv > work/root.pruv
cp pruv.json work/
(cd work && "$PRUVC" root.pruv --manifest pruv.json --emit rs -o gap.rs)
```

Both reject Groups as a generic argument with type/type_argument.
The first is minimal. The second preserves the intended function.

## Structure against hand.rs

The ordered vectors are the result storage. Engine and role sets are small,
and account keys are pairs of engine and account ID. Linear lookup avoids
allocating a composite string per visit and keeps the first name recorded
for each pair. This assumes the declared engine IDs (no newline). Lookup
cost grows linearly with unique accounts. Counts and token sums follow JS
number arithmetic even across the safe-integer boundary.

| Pruv function | Rust counterpart and shape | Diff |
| --- | --- | --- |
| zero, value | Tally::default and unwrap_or_default, scalar values | 0 |
| rounded | rounded, binary64 Math.round semantics at six decimals | 0 |
| add_usage | add_usage, mutable tally and optional scalar records, no allocation | 0 |
| Tally.visit | Tally::visit, borrowed execution, one update with writes | 0 |
| complete | complete, pair of optional numbers, missing wins | 0 |
| Detail.visit | Detail::visit, mutable sum with independently nullable cache fields | 0 |
| attempt_live, inherit_account | Same names, borrowed attempt predicates | 0 |
| executed | Inline evidence predicate in usage_executions, no allocation | 0 |
| usage_executions | Generic mutable visitor, prior and candidate loops, no event list | 0 for Tally and Detail |
| delegation_usage_total | Same name, stack tally and optional result | 0 |
| delegation_row_usage | Same name, stack detail plus running count, optional result | 0 |
| same_id, copy_account | same_id and Option::clone, borrowed comparison, clone only on insertion | 0 |
| record_account | Same name, vector search and mutable update, new engine and optional account strings on miss | 0 |
| record | Same name, vector search and mutable update, owned key on miss | 0 |
| Groups.visit | Groups::visit, three updates for a nonempty engine, borrowed role fallback | 0 |
| copied_turn, running, is_text | Named predicates and inline optional text comparisons, read only | 0 |
| usage_row_of | Same name, one lookup, conditional push, mutable tally and optional usize index | 0 |
| add_usage_row | Same name, one search, additive update or clone on miss | 0 |
| seed | Inline saved-row loop body, replace on match or clone on miss | 0 |
| direct_usage_of | Same name, two borrowed loops, one owned result vector | 0 |
| present, finish | Inline reused-ID test and finish, one compaction pass, move vectors into result | 0 |
| usage_of | Rust passes mutable Groups to usage_executions, Pruv rejects this instantiation | G1 |

The smoke test times only the three matching public entries. It uses
ten alternating pairs per backend, 20,000 direct calls and 50,000 calls
per delegation entry per sample on the first case. Decoding is outside
the timer. Calls include the generated entry checks and LLVM Rust binding.

### Smoke, loaded

Mac, 2026-12-14. Paired median times relative to hand Rust, with flags
only at or above 1.5x.

| Entry | Rust | LLVM |
| --- | ---: | ---: |
| direct_usage_of | 1.220x | **2.367x** |
| delegation_usage_total | 1.061x | **6.897x** |
| delegation_row_usage | **2.103x** | **33.231x** |

The small fixture makes fixed costs prominent. Generated Rust checks
nested lengths at entry. The LLVM direct_usage_of binding checks items and
compactions without building their vectors. The two delegation bindings
still collect both prior and attempts before the mode branch. The smoke
run does not isolate their costs.
