# LMAP-EE — delegation end-state restore at app start (Lair `delegation-restore.ts`)

Lair commit `38275d93`. The decision half only; the host keeps file reads, process checks, wire texts and record writes.

| Piece | Lair file:line | Here |
|---|---|---|
| `clearUnconfirmedCorrection` | `src/backend/delegation-restore.ts:11` | `pub fn clear_corrections(...) -> Vec<i64>` (0/1 per item) |
| `clearUnknown`, `markUnknown` | `src/backend/delegation-restore.ts:21,26` | packed code from `command_end` / `worker_unknown` (`fn pack`) |
| `recordOutputFileError` | `src/backend/delegation-restore.ts:55` | `pub fn error_cut(text, 1000)` (UTF-16 unit end as a byte end) |
| `recordCommandEndError` | `src/backend/delegation-restore.ts:67` | `pub fn end_error_parts(...)` + `error_cut(text, 4000)` |
| `readCommandResult` shape check | `src/backend/delegation-restore.ts:88` | `pub fn result_usable(...)` over host flags |
| `restoreCommandEnd` | `src/backend/delegation-restore.ts:108` | `pub fn command_end(...) -> i64` + `pub fn close_last_run(...)` |
| `markWorkerUnknown` | `src/backend/delegation-restore.ts:146` | `pub fn worker_unknown(...) -> i64` + `close_last_run` |
| `holdRestored` | `src/backend/delegation-restore.ts:155` | `pub fn hold_restored() -> i64` (group code 1; constant as fn, LMAPAL-G2) |
| `recoverDelegationsAtBoot` | `src/backend/delegation-restore.ts:164` | `pub fn stale`, `notice_groups` (+ `fn noticed`, `fn group_of`), `correction_ids` (+ `fn corrects`), `clear_main_apply`, `interrupt_ops`, `live_attempts` |
| `lastAttemptRun` | `src/backend/delegation/runs.ts:122` | `pub fn last_attempt_run(attempt_ids: Vec<String>, id) -> i64` (index or -1) |
| `attemptLive` | `src/backend/delegation-write.ts:906` | `pub fn attempt_live(status) -> bool` |
| `runEndOf` | `src/backend/delegation/contract.ts:241` | `pub fn run_end_of` copied unchanged from `bench/l3/reportframe` (LMAP-BJ) |

Not ported (host): `processExists`, `readOutputTail`, `commandResultFile`, the `holdDelivery` callback, wire texts,
`JSON.parse` and the file read, and every record write (`completedAt ??= now`, `exitCode`, `result`, `restartNotice`,
`restartQueued`, `touched`, the `writes` entries).

Files: `hand/delrestore.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (host glue
for the boot walk, cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

Records are per-field arguments; strings become codes:

- status: reportframe codes (running 0, completed 1, failed 2, timeout 3, stopped 4, interrupted 5, unknown 6,
  preparing 7). mode: engine worker 0, write 1, command 2.
- `command_end` / `worker_unknown` return `status | app-exit << 3 | reason << 4 | process << 8`; reason 0 none,
  1 fileMissingGone, 2 fileMissingUnchecked, 3 notReaped, 4 worker, 5 workerGone, 6 workerUnchecked; process 0 none,
  1 gone, 2 unchecked.
- result `stopReason`: 0 null, 1 stop, 2 disconnect. item `stopReason`: 0 other / absent, 1 closing, 2 timeout.
  `code`: only `=== 0` is read; null is any nonzero.
- `end_error_parts`: 0 none, 1 exit code, 2 signal, 3 unknown signal, +4 notReaped (the texts stay on the host).
- notice group: 0 interrupted, 1 restored, 2 unknown, -1 none; correction hold group 3.
- mainApply state: -1 none, 0 scheduled, 1 other; by: 0 user, 1 auto, 2 absent / other.
- op stage → `interrupt_ops`: -1 keep, 0 was preparing, 1 was writing.
- Every filter (`stale`, `clear_corrections`, `correction_ids`, `clear_main_apply`, `live_attempts`) is a 0/1 flag per
  item so the contract is exact (`forall q: (result[q] == 1) == P(q)`); the host walks the flags in record order.
- `last_attempt_run` takes the run attemptIds with an absent one as `""`. Its contract cannot read the elements
  (LMAPDK-C1), so only the range is proved; the cases cover the rest.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `.slice(0, 1000)` / `.slice(0, 4000)` on UTF-16 units keeps a lone high surrogate when the cut falls inside a pair | `error_cut` drops the whole char. Spec judge: `spec.ts` cuts at a code-point end | accident (a broken char in a saved error text) |
| KD-2 | `lastAttemptRun` never matches a run without `attemptId` | the host passes `""`, so an empty attempt id matches it. Spec judge: `(runs![index].attemptId ?? '') === attemptId` | accident (attempt ids are never empty in Lair) |

Every case where `lair.ts` and `spec.ts` differ is a KD case; the port is compared with the spec there.

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/delrestore/run.py                 # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 38275d93)
PRUVC_RS=<pruvc> python3 bench/l3/delrestore/run.py --only cases    # or mutants / perf
python3 bench/l3/delrestore/run.py --random 4000                    # random boot sessions (default 20000)
python3 bench/l3/delrestore/run.py --lair-copy DIR                  # DIR/src/backend/... at 38275d93
```

The PC Linux lane has no Lair repo: use `work/gate/linuxrun.sh` with `--lair-copy`, or run on the Mac. run.py asserts
the 5 pieces (221 lines) by sha256 at 38275d93, writes `work/lair/lair.ts` and `spec.ts` (a stub header for the
not-ported lines + the exact lines), builds rs/rust and rs/llvm, and compares hand and Pruv against the judge.

## Results (2026-12-05, Mac)

- Cases: 26050 (`A10 E2020 C1020 L2000 B21000`), 0 unexplained differences on rs/rust and rs/llvm; KD judged by spec:
  1030 (E549 C263 L134 B84).
- Mutants: 13/13 killed (12 by the verifier: 10 `ensures`, 2 `invariant_preserved`; `last_run_first` by 127 cases,
  LMAPDK-C1).
- Structure: the same 17 pub fns in the same order as hand, the same loops and branch order.
- Perf: smoke, loaded (load average 8–24). See the LMAP-EE notes.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | notice_groups n=1000 | 0.717 (0.691-0.726) | at or under hand |
| rs/rust | notice_groups n=100000 | 0.866 (0.856-0.878) | at or under hand |
| rs/rust | last_attempt_run n=10000 | 0.924 (0.898-1.002) | noise band (under median) |
| rs/llvm | notice_groups n=1000 | 0.899 (0.897-0.935) | at or under hand |
| rs/llvm | notice_groups n=100000 | 0.936 (0.932-0.943) | at or under hand |
| rs/llvm | last_attempt_run n=10000 | 1.286 (1.246-1.431) | over hand in every run |
