# deltool — LMAP-FM: delegate tool timing and input helpers

Port of the decision half of Lair `src/backend/delegation/tool.ts` at **d4ba65e3** (unchanged through feb81d17), plus
the constants it reads (`src/shared/contracts.ts:1085-1087`, `src/shared/delegation-write-limits.ts:4`). Hand Rust first
(`hand/deltool.rs`), then `root.pruv` in the same shape (same 9 pub fns in the same order, same allocation spots).

## Pieces

| Lair (tool.ts line) | Pruv / hand | Notes |
|---|---|---|
| `DELEGATION_TIMEOUT_DEFAULT` / `CHECK_TIMEOUT_DEFAULT` / `DELEGATION_TIMEOUT_MAX` / `WRITE_TIMEOUT_DEFAULT` | `delegation_timeout_default` 15, `check_timeout_default` 30, `delegation_timeout_max` 120, `write_timeout_default` 30 | constants as fns |
| `workerMinutes` (38) | `worker_minutes(mode, has_timeout, timeout)` | `??` -> `has_timeout` |
| `requestedInput` (41) | `requested_mask(mode, has_target, has_role, folder, has_folder_text, timeout_kind) -> Vec<i64>` | keep mask `[target, role, mode code or -1, folder, timeoutMinutes]`; the kept values are the host's own |
| `remainingMs` (48) | `remaining_ms(deadline_at, has_deadline, created_at, mode, has_timeout, timeout, now_ms) -> Option<i64>` | `None` = NaN; `Date.now()` -> `now_ms` |
| deadline decision of `deadlineGuard` (56) | `guard_delay(deadline_at, has_deadline, now_ms)` | -1 = no timer, else `max(0, deadline - now)` |
| `delegationMinutes` (74) | `delegation_minutes(mode, kind, value) -> Vec<i64>` | `[minutes, error]`, error 0 none / 1 range; the host renders the message |

Not ported: schema / description text, `PreparationTimeoutError`, timers and `AbortController`, `raceDeadline`.

## Entries

- mode code: research 0, generate 1, write 2, check 3, command 4, any other text / non-text / absent 5.
- value kind (host `typeof` / `Number.isInteger`): absent 0, integer 1, other number (fractions, NaN, ±Infinity) 2,
  not a number 3. Integers past i64 are clamped to ±2^53 by the host (out of 1..120 either way). No f64 param (LG-26).
- stamps: `Date.parse` + `Number.isFinite` is the isotime lib `ms_from_iso` (`mod isotime;`, `bench/l3/lib`); the hand
  copies its Rust unchanged.
- domain: |now| <= 8.64e15 (JS time value); stored `timeoutMinutes` |t| <= 1e9 (an integer: Lair writes it only through
  `delegationMinutes`).

## Known differences

- **KD-1** (accident kept out): Node's `Date.parse` also takes non-ISO texts (`2025-12-05T10:00Z`, RFC 1123, a stamp
  without a zone, `+00YYYY` years, ...). The port reads only the ISO forms of R-6k-1. Cases holding such a stamp are
  judged by `spec.ts` (= the exact lines with `Date.parse(` -> `isoParse(`, count 3).
- Node's `setTimeout` fires after 1 ms when the delay is over 2^31-1 ms (a deadline more than ~24.8 days out). That is
  host timer plumbing past `guard_delay`; noted, not tested.

## Run

```
python3 bench/l3/deltool/run.py                       # structure, cases, mutants, perf (needs /Users/spica4345/Projects/lair at d4ba65e3)
python3 bench/l3/deltool/run.py --only cases          # or mutants / perf
python3 bench/l3/deltool/run.py --lair-copy DIR       # DIR holds the three src/ files as they are at d4ba65e3
```

On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/deltool/run.py --only cases
--lair-copy <copy>'` (exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`. `run.py` asserts each of the 47 judged lines occurs once at d4ba65e3, writes
`work/lair/lair.ts` (a two-line stub for the `engineText` / `ENGINE_TEXT` imports, then the lines) and `spec.ts`, runs
`judge.mjs` (Node strips the types; `Date.now` pinned per case, `setTimeout` recorded) and compares hand and Pruv on every
case line on rs/rust and rs/llvm. Mutants are string edits of `root.pruv`; only a verifier diagnostic or a case
difference kills one.

## Results (2026-12-05)

- cases: 100,792 (C 1, W 20,000, Q 20,000, M 20,592, G 20,095, D 20,104) on rs/rust and rs/llvm, 0 unexplained
  differences; 3,667 KD-1 cases (G 1,580, M 2,087) judged by spec (PC Linux lane).
- mutants: 8/8 killed — 4 by the verifier (ensures), 4 by cases (`remaining_ms` has no ensures: LMAPEI-C2).
- perf: smoke, loaded (Mac load 21-32, 5 rounds of 1,000,000 calls; ratio Pruv / hand):

| cell | rs/rust | rs/llvm |
|---|---|---|
| remaining_ms L | 0.72 | 0.71 |
| delegation_minutes M | 22.6 | 12.2 |
| requested_mask M | 30.9 | 13.0 |

  The two Vec cells split at the allocation: hand `Vec::with_capacity(n)`, Pruv `vec_new` + `vec_reserve` lowered to
  `Vec::new()` + `reserve(n)` (grow path, push capacity checks kept). With the hand in the same reserve shape (probe,
  not kept): 1.00 / 1.37 on rs/rust, 0.89 / 0.87 on rs/llvm. Row LMAPFM-P1 (no capacity constructor in Pruv). Every
  number here is a smoke, owed to REMEAS-2.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | remaining_ms 1000000 | 0.837 (0.833-0.866) | at or under hand |
| rs/rust | delegation_minutes 1000000 | 0.999 (0.988-1.014) | noise band (under median) |
| rs/rust | requested_mask 1000000 | 1.997 (1.981-2.007) | over hand in every run |
| rs/llvm | remaining_ms 1000000 | 0.806 (0.787-0.853) | at or under hand |
| rs/llvm | delegation_minutes 1000000 | 0.998 (0.994-1.013) | noise band (under median) |
| rs/llvm | requested_mask 1000000 | 1.001 (0.995-1.006) | noise band (over median) |
