# LMAP-OO actionstore

Ports the eight pure verdicts of the Lair action store at commit `dc75b4738`. The judge runs Lair's `createActionStore` on Node 26.4 `DatabaseSync(':memory:')`; a Rust host model feeds the same inputs to the hand Rust and the Pruv verdicts and prints each observable result.

| Lair file and lines | Pruv and hand Rust function | Compared with Lair original |
|---|---|---|
| action-store.ts:102-110 | `claim_state` | yes, C |
| action-store.ts:57-62, 64-69, 118-127 (state text) | `event_state` | yes, I, U and X |
| action-store.ts:57-62 | `insert_event_allowed` | yes, I |
| action-store.ts:31-32 | `close_events_guard` | yes, K |
| action-store.ts:35-38 | `close_trim_needed` | yes, K |
| action-store.ts:64-69 | `update_trim_needed` | yes, U |
| action-store.ts:76-87 | `ai_accept_plan` | yes, A |
| action-store.ts:91-94 | `ai_used_count` | yes, V |
| action-store.ts:118-127 | `answer_verdict` | yes, X |

The full path is `src/backend/automation/action-store.ts`. The runner checks the SHA-256 of the whole 129-line file, of line 1, of line 5 and of each line range in the table; no Lair text is copied here. Line 5 of the generated copy is replaced so it points at the insert and trim stubs. The insert stub runs the INSERT from `store-automation.ts`; the trim stub records the schedule ids it was called with.

## Inputs and results

Hand Rust and Pruv have the same two enums and nine functions in the same order; the runner compares names, parameters and result types.

`ClaimState` is `Pending | Done | Failed | Unknown`. `EventState` is `Pending | Waiting | Closed | Other`.

| Verdict | Inputs and result |
|---|---|
| `claim_state(fresh, saved)` | A fresh claim is `Pending`. A duplicate claim maps the stored text: `done`, `failed`, `unknown`; any other text, including a missing one (`""`), is `Pending`. |
| `event_state(s)` | `pending`, `waiting`, `closed`, else `Other`. For a missing state key the host passes `EventState::Other`. |
| `insert_event_allowed(open_exists)` | False when a pending or waiting event exists for the same schedule. |
| `close_events_guard(n_states)` | True when the list of states to close is non-empty. |
| `close_trim_needed(closed)` | True when the UPDATE changed a positive number of rows. |
| `update_trim_needed(state)` | True for `Closed`. |
| `ai_accept_plan(fresh, count)` | `None` for a duplicate accept; a fresh accept returns today's count + 1, or 1 when today has no row. |
| `ai_used_count(count)` | Today's count, or 0 when today has no row. |
| `answer_verdict(event)` | True (resume) when the event found for the requested schedule is `Waiting`. |

The two counter verdicts take the host daily-counter range (`count < 1000000000000`) as their contract. The contract of `claim_state` states the result for a fresh claim and for each stored text (`done`, `failed`, `unknown`, any other). The text-to-state mapping of `event_state` has no contract; the cases and mutants cover it.

SQL, schema, JSON I/O, date generation, transactions, trim execution and event-object construction belong to the host. On a fresh AI accept the host deletes older dates in SQLite BINARY order and upserts the count the verdict returned. On resume, the Node judge checks that the return value equals the stored object and that retry count and cause, state, timestamp-field removal, values merge and the optional resumed field match the spec. For X, an event of another schedule yields no lookup result and the stored state is unchanged.

## Running

From the repository root:

```sh
python3 bench/l3/actionstore/run.py --only cases
python3 bench/l3/actionstore/run.py --only mutants
python3 bench/l3/actionstore/run.py --only perf --rounds 11 --cells claim,plan,M
```

The pinned commit is read from the Lair checkout named by `LAIR_REPO` (default `/Users/spica4345/Projects/lair`); `--lair-copy DIR` reads `DIR/src/...` instead. Generated files go under `work/`.

The default is 1,065 boundary cases, 6,000 random cases reproducible with `--seed`, and 548 fixed cases: each stored claim and event state text with every U+0000-U+001F, `"`, backslash, U+2028, U+2029 and U+FEFF appended and prepended, plus empty close lists and empty counter lists. Boundary combinations cover stored-state case and whitespace, NUL and non-ASCII, isolation between schedules, empty or duplicate close lists, counters near the cap, non-ISO and empty dates, and presence or absence of resume metadata. Cases are compared with the Node output on both rs/rust and rs/llvm; the 16 mutants use rs/rust.

The judge's JSON input is a list of `[family, args]`; the harness receives the same string arguments separated by spaces. The list `-` is an empty list. In C, `-` and in I list entries `_` mean the empty string; in I, `~` means the state key is missing; in U/K/X, `nostate` means the state key is missing. A date argument `-` is the empty date, and an empty date in a counter list is written `:count`. In X, a first argument of 2 is a row that exists for another schedule, and a third argument of 0 omits the resumed metadata.

Perf uses 100,000 generated inputs in the S cells `claim` and `plan` and the M cell `M`; M calls all nine functions. The lane order alternates every round, and the median, allocation count, peak heap and matching checksum are reported.

No known differences. Nothing is classified as an intentional difference, bug or accidental difference.
