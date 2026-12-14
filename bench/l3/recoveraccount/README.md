# Continue with another account

Shadow of Lair `src/backend/recovery-account.ts` at
`a7f4954576040cb376aa41401e4b7c8c79fef16c`. All sessions, turns, engines,
read failures and timers are synthetic. Nothing sends a request or reads a login.

## Run

Use Python 3.9+, Node with stripTypeScriptTypes (tested on 26), git, tar, recent Rust,
LLVM 22 clang and a release pruvc. From the Pruv repository root run

```sh
python3 bench/l3/recoveraccount/run.py --smoke
```

Set `LAIR_REPO` (default `~/Projects/lair`), `PRUVC`
(default `pruvc-rs/target/release/pruvc`) or `CLANG` to override paths.
Omit `--smoke` for correctness only. The runner extracts the pinned sources with
git archive, stages dependencies in ignored `work/`, verifies the staged root and
emits Rust and LLVM together. It checks SHA-256 on each output line. The expected
5,658 lines on each of TS, hand Rust, Pruv Rust and Pruv LLVM have aggregate SHA-256
`5c9e622d105f68660c119e41f7714584ad11cd713b4ede1574e05d143a1007b8`.

## Boundary and coverage

- The read intent selects account or engine and a 30,000 ms deadline. The caller
  already has both identifiers. The archived TS races synthetic success, rejection
  and noncompletion against a virtual timer. Both Rust and Pruv take the available
  snapshot after that effect. The reset scan ignores scoped windows, chooses the
  latest full future window, then falls back to the single reset. ISO inputs follow
  the shared isotime date, UTC and offset grammar. V8 legacy date heuristics are
  outside the input domain. Percentages are finite and minutes are integral.
- The dependency fixture supplies idle, pickable and ready outcomes and the
  selected account's info, credits setting, recovery chain and filled turn details.
  Product code decides which checks apply and in what order. The oracle checks
  unchanged turn identity and untouched chain metadata. The result projection
  includes turn id, destination, effort, delivery slot and the complete redelivery.
  The three injected failures are opaque tags. All six module errors include the
  wire key, effort argument, fallback sentence and English or Korean rendering.
- The generator exercises all ten engines, seven states, old records, absent and
  empty values, reset and evidence boundaries, explicit empty model aliases,
  exact/resolved/family precedence, default and named targets and simultaneous
  failures. The populated fixture carries unrelated session and turn fields as
  inert metadata. The judge decodes the fields used by this module.
- Chain delivery is also checked separately with missing, reversed and truncated
  endpoints, missing text, complete and partial overlap, duplicate children, long
  chains, NUL, Korean and astral characters. Reverse selection checks readability
  before size. Forward assembly preserves first occurrence order, caps each id list
  at 50 and counts the two newlines per join toward 90,000 UTF-16 units.
- Staging shares rolepolicy's model lookup, effort membership and picked-limit
  predicates with both implementations. The pinned stored fallback for
  claude-sonnet-5-5 is covered by the sonnet family match. Staging preserves optional
  aliases and uses isotime for raw timestamps including epoch zero. It also reuses
  startaccount option helpers, threadslot copied_turn and sourcebudget thread_slot.
  All text and decisions are in Pruv. No trusted product functions are needed.

## Function shape

The table compares source types, ownership, loops and allocations. The smoke test
alternates ten hand/backend pairs with 20,000 calls per sample, excluding fixture
decoding and including generated entry checks and LLVM binding conversions.

| Function | Hand Rust and Pruv | Diff |
| --- | --- | --- |
| read_limits_capped | Borrow optional account, return two scalars, no loop or allocation | 0 |
| recovery_reset_at | Borrow optional Info, one window scan, optional i64, no allocation | 0 |
| utf16_units | Borrow str, one scalar scan, usize, no allocation | 0 |
| chain_delivery | Borrow items and two ids, two position searches and reverse selection, borrowed item vector and id set, forward merge with two borrowed sets, two owned id vectors and one text buffer, Carry result | 0 |
| supported | Borrow info, model and effort, lookup and membership, no allocation | 0 |
| refuse | Reason, language and borrowed effort, owned messages/key and optional argument, no loop | 0 |
| usage_limit | Borrow failure, optional literal equality as in Rust as_deref, no allocation | 0 |
| plan_account_continue | Borrow session, optional turn/account and dependencies, move delivery into owned plan or return refusal. Rust Result and Pruv Decision have different nominal types | 1 |

Only read, reset and chain are timed. The plan result type is tracked as
`SHADOW-RECOVERACCOUNT-G1`. Its isolated repro is outside the verified build.

```sh
cd bench/l3/recoveraccount
"$PRUVC" gaps/plan.pruv --emit rs -o work/probe.rs
"$PRUVC" gaps/plan.pruv --emit ll -o work/probe.ll
```

Both commands currently report `type/foreign_owned_type` at 4:5,
`crate::Plan cannot be a type argument`.
