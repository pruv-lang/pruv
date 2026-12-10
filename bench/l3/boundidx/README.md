# LMAP-DJ — bound engine thread index (Lair `engine-import/bound.ts`)

Lair commit `dc75b4738` (re-pinned by LMAP-ACF; the file did not change). The runner checks lines 15–27, 30–32,
35–45 and 48–55 of `src/backend/engine-import/bound.ts` by number and sha256 and stores no Lair source text.

| Piece | Lair file:line | Here |
|---|---|---|
| `sessionThreads` | `src/backend/engine-import/bound.ts:15` | the body of `fn walk` (no generator: one loop per session builds each key in yield order: origin, forks, cli, slots) + `fn key`, `fn cli_key`, `fn slot_key`, `fn colon_at` |
| `excludedFromBound` | `src/backend/engine-import/bound.ts:30` | `pub fn excluded_from_bound(temporary: bool, host_temporary: bool) -> bool` |
| `boundSessionIndex` | `src/backend/engine-import/bound.ts:35` | `pub fn bound_session_of(...) -> Vec<i64>` |
| `boundThreadIndex` | `src/backend/engine-import/bound.ts:48` | `pub fn bound_thread_keys(...) -> Vec<String>` |

Not ported: the `isTemporary` callback (the host calls it and passes `host_temporary`), the `Iterable` / `Map` / `Set`
plumbing, the `BoundThread` object.

Files: `hand/boundidx.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases +
perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

The record shape (one `Vec<Session>` with `Option` and nested `Vec` fields, `Vec<usize>` indexes) is not ported yet: the
pushes in the nested fork and slot loops need `len < 2^40`, and no invariant can derive that from the lengths of the
single nested Vecs, because their sum over all sessions has no bound (GAPS LMAPACF-G1). A run-time guard that the hand
Rust does not have is not accepted, so `walk` and the two entries keep the per-field lists, and KD-1 / KD-2 stay.

Sessions are per-field lists (LMAPAM-P1), one element per session in iteration order:

- `temporary: [i64]` — 1 when `session.temporary === true`, else 0; `host_temporary: [i64]` — 1 when the host's
  `isTemporary(session.id)` is true.
- `engine: Vec<String>` — `session.engine` ("" when absent).
- `origin_engine`, `origin_thread: Vec<String>` — `externalThread.engine` / `.thread` ("" engine = no externalThread).
- `fork_end: [i64]`, `forks: Vec<String>` — all sessions' `externalThread.forks` flattened; session i's forks are
  `forks[fork_end[i-1]..fork_end[i]]` (cumulative ends, `fork_end[-1]` = 0).
- `cli: Vec<String>` — `terminal?.cliSession` ("" when absent).
- `slot_end: [i64]`, `slot`, `slot_thread: Vec<String>` — `Object.entries(engineThreads ?? {})` flattened in that order
  (the host reads the object, so integer-like slot names come first, ascending), `slot_thread` = `bound?.threadId` (""
  when absent).

`bound_thread_keys` returns the unique `engine:thread` keys in first-seen order (= the Set's insertion order; the host
builds the Set). `bound_session_of` returns, for each of those keys, the index of the first session that binds it (= the
Map's first-wins value; the host maps index → session id). The seen set is a local `HashSet<String>` (LG-SET-1); no
`HashSet` result (LMAPCF-G3) and no `String` map values (LG16-F2).

The `requires` pin the boundaries: per-session lists have the same length, `slot_thread` matches `slot`, the ends lie in
`0..=len(list)` and do not decrease. `bound_session_of` ensures each index is in range, never names an excluded session,
and does not decrease; both entries ensure at most `2 * sessions + forks + slots` results.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `if (origin)`: an `externalThread` with `engine: ""` yields `:thread` and `:fork` keys | "" engine = no externalThread; spec judge `if (origin && origin.engine)` | accident (EngineId is never "") |
| KD-2 | `session.engine ?? 'codex'`: `engine: ""` gives `:cli` | "" = absent → `codex:cli`; spec judge `session.engine \|\| 'codex'` | accident (EngineId is never "") |
| KD-3 | any length | a text of 2^39 bytes or more gives "" instead of a key (the `string_with_capacity` / `push_str` bound) | unreachable from a real host; not in the cases |

The spec column of the judge runs the unchanged Lair functions on sessions without an empty-engine `externalThread`
(KD-1) and without an empty `engine` (KD-2); every case where the two columns differ must meet one of those rows (run.py
asserts it), and the port is compared against the spec.

## How to run

```
python3 bench/l3/boundidx/run.py                    # structure, cases, mutants, perf
python3 bench/l3/boundidx/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/boundidx/run.py --random 3000      # random cases on top of the edge set (default)
python3 bench/l3/boundidx/run.py --lair-copy DIR    # DIR/src/backend/engine-import/bound.ts as it is at dc75b4738
```

On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/boundidx/run.py --only cases
--lair-copy <copy>'` (exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`. Without `--lair-copy` the file is read with `git show` from the repository named by
`LAIR_REPO` (default `~/Projects/lair`). `run.py` writes the checked ranges to `work/lair/bound.ts`, builds both back
ends, and compares every case line (`keys|indices`) against the judge. The judge also checks that the Map's key order
equals the Set's. 50 of the cases are fixed boundaries (excluded sessions, slot names, empty and repeated keys, control
characters).

## Structure vs hand Rust

Same functions (`excluded_from_bound`, `colon_at`, `key`, `cli_key`, `slot_key`, `walk` returning `Bound { keys, at }`,
the two entries), same loops (one scan in `colon_at`; in `walk` the session loop with the fork and slot loops inside),
same branches in the same order. `run.py --only structure` compares functions, types, loops, reservations and pushes
(0 differences). `len(..) != 0` in Pruv is `!is_empty()` in hand Rust.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | at n=1000 | 1.007 (1.006-1.037) | over hand in every run |
| rs/rust | keys n=1000 | 0.985 (0.936-1.066) | noise band (under median) |
| rs/rust | at n=100000 | 1.017 (1.009-1.194) | over hand in every run |
| rs/rust | keys n=100000 | 1.023 (1.003-1.054) | over hand in every run |
| rs/llvm | at n=1000 | 1.050 (0.914-1.082) | noise band (over median) |
| rs/llvm | keys n=1000 | 1.063 (0.883-1.228) | noise band (over median) |
| rs/llvm | at n=100000 | 0.953 (0.945-0.986) | at or under hand |
| rs/llvm | keys n=100000 | 0.942 (0.709-1.000) | at or under hand |

## Smoke with memory (LMAP-ACF, PC Linux, 2026-12-11)

Median of 5 alternating processes of 9 rounds, one lane per process; ratio = Pruv / hand. GAPS LMAPACF-P1..P8.

| back end | cell | time | peak heap | max RSS |
|---|---|---|---|---|
| rs/rust | keys n=1000 | 1.049 | 1.000 | 1.000 |
| rs/rust | at n=1000 | 1.039 | 1.000 | 1.000 |
| rs/rust | keys n=100000 | 1.013 | 1.000 | 0.999 |
| rs/rust | at n=100000 | 1.003 | 1.000 | 0.996 |
| rs/llvm | keys n=1000 | 0.976 | 1.602 | 1.000 |
| rs/llvm | at n=1000 | 1.012 | 1.602 | 1.000 |
| rs/llvm | keys n=100000 | 0.974 | 1.915 | 1.374 |
| rs/llvm | at n=100000 | 0.939 | 1.915 | 1.370 |

The rs/llvm memory comes from its string set: 40-byte slots at a maximum load of 7/16, against 25 bytes per bucket at
7/8 in the hand's `HashSet`.
