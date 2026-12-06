# LMAP-OO actionstore

Ports the eight pure verdicts of the Lair action store at commit `ea9c703a`. The judge runs Lair's `createActionStore` on Node 26.4 `DatabaseSync(':memory:')`; a Rust host model feeds the same inputs to the hand Rust and the Pruv verdicts and prints each observable result.

| Lair file and lines | Pruv and hand Rust function | Compared with Lair original |
|---|---|---|
| action-store.ts:102-110 | `claim_state` | yes, C |
| action-store.ts:57-62 | `insert_event_allowed` | yes, I |
| action-store.ts:31-32 | `close_events_guard` | yes, K |
| action-store.ts:35-38 | `close_trim_needed` | yes, K |
| action-store.ts:64-69 | `update_trim_needed` | yes, U |
| action-store.ts:76-87 | `ai_accept_plan` | yes, A |
| action-store.ts:91-94 | `ai_used_count` | yes, V |
| action-store.ts:118-127 | `answer_verdict` | yes, X |

The full path is `src/backend/automation/action-store.ts`. The runner checks the SHA-256 of the whole 129-line file, its first line and line 5. Line 5 of the generated copy points at the insert and trim stubs; every other line is checked byte for byte against the original. The insert stub runs the INSERT from `store-automation.ts:80`; the trim stub records the schedule ids it was called with.

## Inputs and results

| Verdict | Inputs and result |
|---|---|
| `claim_state` | Stored state code: 0 pending/other/missing, 1 done, 2 failed, 3 unknown. A fresh claim returns 0; a duplicate claim returns the stored code. |
| `insert_event_allowed` | False when a pending or waiting event exists for the same schedule. |
| `close_events_guard` | True when the list of states to close is non-empty. |
| `close_trim_needed` | True when the UPDATE changed a positive number of rows. |
| `update_trim_needed` | True when the state code is 3. Event state codes: 0 other/missing, 1 pending, 2 waiting, 3 closed. |
| `ai_accept_plan` | A duplicate accept returns -1; a fresh accept returns count + 1 when today's row exists, else 1. |
| `ai_used_count` | Today's count when the row exists, else 0. |
| `answer_verdict` | 1 (resume) when the event found for the requested schedule is waiting, else 0 (undefined). |

The two counter verdicts use the host daily-counter range `0 <= count < 1000000000000` as their contract. The host builds the codes needed for state comparison. The hand Rust verdicts do no byte walking or indexing; the harness hex decoding uses `u8` for bytes and `usize` for indexes.

SQL, schema, JSON I/O, date generation, transactions, trim execution and event-object construction belong to the host. On a fresh AI accept the host deletes older dates in SQLite BINARY order and upserts the count the verdict returned. On resume, the Node judge checks that the return value equals the stored object and that retry count and cause, state, timestamp-field removal, values merge and the optional resumed field match the spec. For X, an event of another schedule yields no lookup result and the stored state is unchanged.

## Running

From the repository root:

```sh
python3 bench/l3/actionstore/run.py --only cases --lair-copy bench/l3/actionstore/lair-copy
python3 bench/l3/actionstore/run.py --only mutants --lair-copy bench/l3/actionstore/lair-copy
python3 bench/l3/actionstore/run.py --only mutants --no-verify --mutants 0:4 --lair-copy bench/l3/actionstore/lair-copy
python3 bench/l3/actionstore/run.py --only perf --rounds 11 --cells claim,plan,M --lair-copy bench/l3/actionstore/lair-copy
```

Without `--lair-copy` the pinned commit is read from a Lair checkout. Generated files go under `work/`.

The default is 1,065 boundary cases plus 6,000 random cases reproducible with `--seed`. Boundary combinations cover stored-state case and whitespace, NUL and non-ASCII, isolation between schedules, empty or duplicate close lists, counters near the cap, non-ISO and empty dates, and presence or absence of resume metadata. Cases are compared with the Node output on both rs/rust and rs/llvm; mutants use rs/rust.

The judge's JSON input is a list of `[family, args]`; the harness receives the same string arguments separated by spaces. The list `-` is an empty list. In C, `-` and in I list entries `_` mean the empty string; in I, `~` means the state key is missing; in U/K/X, `nostate` means the state key is missing. A date argument `-` is the empty date, and an empty date in a counter list is written `:count`. In X, a first argument of 2 is a row that exists for another schedule, and a third argument of 0 omits the resumed metadata.

Perf uses 100,000 generated inputs in the S cells `claim` and `plan` and the M cell `M`; M calls all eight verdicts. The lane order alternates every round, and the median, allocation count and matching checksum are reported. LMAPJE-P1, LMAPKR-P1 and LMAPLG-P1 give the performance context for small functions taking bool arguments. LMAPIW-P1, LMAPKF-C1 and LMAPGI-G1 do not apply: the port has no text input and no list result.

No known differences. Nothing is classified as an intentional difference, bug or accidental difference.
