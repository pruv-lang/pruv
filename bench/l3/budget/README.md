# Request budget shadow

The shadow judge covers Lair `ff223ee4f` in `src/backend/request-budget.ts`,
`src/shared/request-budget.ts` and `src/logic/budget-display.ts`. The older
`bud_*`, `harness.rs` and M-series experiments are independent.

## Run

Node 26, Python 3.9+, Rust and clang 22. Set `PRUVC` to a release compiler and
`LAIR_REPO` to the Lair checkout if outside the defaults.

```sh
python3 run.py --time
python3 run.py --stage gaps
```

The runner uses read-only git archive and checks five source hashes. To reuse
an extracted archive pass `--lair-copy DIR`. The oracle strips TS types, expands
the constructor parameter property to an assignment, and binds the archived
engineText function and shared constants. Only time, timers, identity, service
queries and effects are simulated. No account or persisted conversation is read.

The stages are `oracle`, `verify`, `hand`, `generated`, `native`, `judge`, in order.
Use `--stage NAME` to run one. `verify` assembles the source units into one
namespace under work/, imports the existing Pruv ECMAScript trim library and
emits verified Rust and LLVM together. No verification opt-out. The optional
`gaps` stage expects the exact three diagnostics recorded in gaps/. The timing
option measures only budget_refusal in optimized binaries over eleven
alternating rounds, each with a warm-up and five batches of 100,000 calls.

Expected result: **3,550 equal rows** in TS, hand Rust, emitted Rust and LLVM.
The judge checks a SHA-256 per row in work/hashes.json. Combined TS output
SHA-256 is `ece1bdb04429df957886438abd43c78f04173fcac64d1428be55c2e1a1247984`.

| Rows | Coverage |
|---:|---|
| 3,182 | Stateful operations including simultaneous charges, equality vs overrun, dangling refs, fallback halt reason, timers, early/late fire, waits, restore, close/reopen, auto-continue, stop/queue effects, display in both modes |
| 240 | Both languages, missing/closed/halted budgets, minimal and full cards, invalid field types, counts, labels and states, empty arrays, 5/6 items, ECMAScript whitespace, Korean, NUL, astral UTF-16 boundaries, 16 KiB strings |
| 120 | Five wire keys and amounts, both languages, limited/unlimited, six amounts including minute boundaries and a large safe integer |
| 8 | Missing and configured units, presets, minimum, maximum, custom settings, default size and auto-continue limit |

## Boundary

The caller supplies one owner session, the requested reference, a fresh ID,
epoch milliseconds, a unit, pending/running service data and the event.
Session, budget and turn identifiers used only for identity are interned integer
handles. Run and activity keys are UTF-8. The ID slice is just the list of
running delegations. Budgets, counts, state, actions, display parts, cards and
messages use typed records, enums and owned collections. There is no trusted
Rust product code. The host performs no text clipping, translation or budget
policy. The test harness only encodes fields and invokes the typed operations.
Only the hand lane also updates the per-turn activity map.

The session header carries card presence and the working author's ID. On a
successful validation the card payload is produced separately by make_card,
and stopped_ids supplies the payload of a new halt. The caller stores these
outputs with the session. The in-memory clock and persisted activeSince are
separate. Timers are absolute deadlines. Saving, notifying, stopping and
releasing are ordered actions, with no live side effects. Input timestamps
are decoded, with missing or invalid dates represented as None. The tests
use well-formed Unicode, bounded signed integer counters and integral epoch
milliseconds. See step for exact bounds. Target numbers use binary64 with a
signed 64-bit storage domain. Lone UTF-16 surrogates, out-of-domain counts,
real scheduling latency and cross-session storage are outside this judge.

## Shape review

Each name in a row has the indicated verdict for types, ownership, loop passes
and allocation sites. Zero compares product code, excluding the checked entry
ABI, proof clauses, and library internals such as decimal formatting.

| Functions | Shape | Rust and Pruv |
|---|---|---|
| current, is_halted, has_card | 0 | Borrowed session and event, scalar predicates |
| default_size, factor, scaled, preset, minimum, maximum, default_budget, budget_unit_of, auto_continue_max | 0 | Copy values, fixed fields, no heap |
| open, settle, close, halt, begin, refresh, fire | 0 | Mutable session and effect records, optional times, no containers copied |
| charge, raise, decide, stop_auto, apply | 0 | Mutable session, typed input and reply, explicit counter priority and atomic updates, no loops or allocation |
| minutes, part, display | 0 | Scalar time and optional limits, two output vectors with the same pushes |
| counter_name, counter_key, no_limit, refusal_pre, refusal_post, continue_pre, continue_post, error_text | 0 | Literal static strings |
| used_of, limit_of | 0 | Borrowed record and counter match |
| push_limit, push_amount, limit_text, budget_text, budget_refusal, budget_continue_text | 0 | Move one pre-sized builder, decimal append into the same allocation, no intermediate strings |
| budget_card_missing, refusal_wire | 0 | One owned text or wire key and scalar fields |
| valid_text, count_ok, valid_state, working_author, target_number | 0 | Borrowed Unicode trim, UTF-16 unit count or scalar predicates, no heap |
| run_state, first_activity | 0 | One scan of the borrowed map, one set insertion owning a key |
| action, actions, stopped_ids | 0 | Scalar action, one output vector with ordered pushes and one ID loop, copied halt IDs |
| update_run | 0 | Mutable map, one owned key on start, borrowed key on wait and end, in-place value update |
| note_tool, forget_turn | G2 | A set as map value is rejected |
| valid_lines, clean_lines | G3 | Borrowed Vec of strings in emitted Rust vs a slice in hand Rust |
| valid_checks, clean_checks | G4 | Borrowed Vec of check records vs a slice |
| check_card, make_card | G3, G4 | Same validation passes and owned outputs, both input borrow differences |

All three compiled lanes execute update_run on the same commands and check
the full run map and the change flag against independent fixture expectations.
The Pruv test entry replays commands since the last clock reset so no mutable
map crosses the host boundary. It computes run_state from the resulting map.
For G2 the Pruv lanes still receive per-turn prior activity keys and exercise
first_activity and downstream decisions. Only hand Rust maintains the outer
turn map. G3 and G4 are interface gaps. The card logic runs on both backends,
but its emitted borrow types differ. None of these paths are timed. replay.pruv
contains test-only ABI projections, including preserving absent vs empty vectors.
