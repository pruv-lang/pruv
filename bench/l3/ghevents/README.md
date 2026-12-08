# LMAP-QL: GitHub-events pure parts (Lair 5f14b25b)

Port of the pure parts of Lair `src/backend/github-events.ts` (Lair commit `5f14b25b`, repo `~/Projects/lair`): the
constants, `needsOf`, `mergeNeeds`, `pollQuery`, `repoParts`, `writesAllowed`, `draftKey`, `matchEvents`, `mergeSeen`.
The host keeps `pollRepo`, `permission` / `cachedPermission`, timers, `Date.now`, logging, JSON reads (`readPr`), and
`Date.parse` (it hands the parsed ms in as `Option<i64>`); `new Date(now).toISOString()` is host-made too (`now_iso`,
`stamp`).

## Files

| File | What |
|---|---|
| `hand/ghevents.rs` | hand Rust: `enum EventKind / Verdict / Skip`, structs, `Vec<Event>`, `&[T]` slices, stable `sort_by`, `HashSet<&str>` |
| `root.pruv` | the Pruv port, same functions and the same record shapes where the language allows (rows below) |
| `pruv.json` | manifest |
| `harness.rs` | parses case lines into the hand structs, runs the hand and the Pruv lane, prints both the same way; `perf` mode (counting allocator, peak heap, RSS) |
| `judge.mjs` | Node judge over the Lair lines (`lair.ts`) and the port's rules (`spec.ts`) |
| `run.py` | build (`--proof-cache`, `--module-cache`, rs/llvm link through `llvm_lto.bench_link_args`), cases, mutants, perf |

## Lair lines judged (re-verified against `git show 5f14b25b:src/backend/github-events.ts`)

run.py asserts the first line of each range; the ranges are the judged lines (175 lines).

| Piece | Lines |
|---|---|
| constants | 13-28 (`EVENT_OLD_MS` 13, `EVENT_FORGET_MS` 15, `SEEN_MAX` 16, `PENDING_MAX` 17, `POLL_EVERY_MS` 19, windows 23-26); `PR_FIELDS` 62 |
| `needsOf` | 35-39 |
| `mergeNeeds` | 41-43 |
| `pollQuery` | 64-72 |
| `repoParts` | 75-79 |
| `writesAllowed` | 152 |
| `draftKey` (+ `lower`, `isoOrUndefined`) | 224 (226-227) |
| `matchEvents` | 237-359 |
| `mergeSeen` | 362-369 |

The brief's numbers (constants 14-34, pollQuery 64-73, repoParts 75-80, matchEvents 237-360) are off by a line or
more at this commit; the table is what the file has.

## How to run

```
python3 bench/l3/ghevents/run.py                      # cases, mutants, perf (both back ends)
python3 bench/l3/ghevents/run.py --only cases [--seed N] [--random N]
python3 bench/l3/ghevents/run.py --only mutants [--mutant NAME]
python3 bench/l3/ghevents/run.py --only perf [--rounds 9] [--sizes 2000,20000]
python3 bench/l3/ghevents/run.py --lair-copy DIR      # DIR/src/backend/github-events.ts at 5f14b25b (no Lair repo)
```

`PRUVC_RS` is the compiler (the shared bench setup picks it up). The cases are boundary pins (ages 7 d / 90 d +-1 ms,
`armedAt` +-1 ms, drafts, ready transitions, checks, permissions, pending 19-25, windows 29/30, seen 1999-2501) plus
random `matchEvents` / `mergeSeen` / `repoParts` inputs. Both back ends run hand and Pruv against the judge; the run
fails on any difference not explained below.

## Known differences (KD)

- KD-1: `lower()` in Pruv folds ASCII only; hand and Lair use full Unicode lowercase. Two pins (non-ASCII capitals in
  an author and a label) are judged hand-vs-Lair, Pruv-vs-spec.
- KD-2: the key tie-break of `byTime` (`localeCompare` in Lair) is byte order in hand and Pruv. `spec.ts` swaps it in;
  the generated keys do not reach a tie where ICU order and byte order differ.
- KD-3: `Date.parse` is the host's. A time is `[text, ms or null]`; the judge asserts `Date.parse(text)` is that ms.
- KD-4: a comparator mixing NaN and numbers is not transitive and its sorted order depends on the sort algorithm; bad
  times are generated only in cases that sort at most two events.
- KD-5: Pruv clamps ms to the Date range (+-8.64e15) before arithmetic; hand does not (not reachable from a real
  `Date.parse`).
- KD-6: text longer than 1 GiB hits a guard in Pruv (list elements are read from a file of a few MiB).
- KD-7: the permission callback is a `perms` table the host fills for the logins it knows; `Retry` and an absent login
  are different (absent goes to `needPermission`), as in Lair.

## Shape differences (Pruv vs hand; each has a GAPS row)

Hand Rust is not reshaped. Records, enum fields, `Option` fields and `Vec` fields are the hand shape (R-6p-21, GAPFIX-3):
`Event { kind: EventKind, at_ms: Option<i64>, .. }`, `State { latest: Option<Event>, pending: Vec<Event>, .. }`,
`SkipLine { event: Option<Event>, .. }`. `sort_by` is `vec_sort_by` with the `by_time` comparator on rs/rust and rs/llvm (R-6z2-5, GAPFIX-5 / GAPFIX-5L;
LMAPQL-G4 closed, rs/llvm build checked in REPORT-2). What is still different (`work/lgapplan/GAPS.md`):

- `match_events` returns `MatchOutput` and `merge_seen` returns `MergedSeen`, one entry each as in hand Rust (R-6f-21, GAPFIX-4).
- the accumulator `Acc` is an `inout` record (an `inout Vec<T>` parameter cannot be grown: `immutable`, no whole reassignment), hand pushes into `&mut Vec`.
- the entries take `take state: State`: `match state.latest { Some(e) => .. }` on a read param is `type/foreign_borrow`
  (GAPFIX3B-G1).
- closure verdict -> `Vec<Perm>` table.
- `Vec<&Event>` / `Vec<&PolledPr>` -> index `Vec<i64>` and copies (`copy_event` where a borrowed element must become an owned one).
- a record field cannot be a borrowed set key -> the pending keys are copied to a `Vec<String>` first.
