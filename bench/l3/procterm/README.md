# LMAP-NA · procterm

Three pure decisions ported from `src/backend/process-tree.ts` of Lair `417befa1`. The Node oracle checks the SHA-256 of original lines 91–170 row by row, strips the types, and runs the original functions against scripted host answers.

| Entry | Original lines | Decision |
| --- | --- | --- |
| `same_process` | 91–97 | With no current start ID, report whether the PID exists; otherwise compare it with the recorded ID. |
| `merge_tree` | 103–118, merge 107–117 | The result is false when the group result is false or the remaining count is nonzero; otherwise null. |
| `terminate_plan` | 120–170, ownership fix 128–133, job object 134–144 | Apply the host-supplied facts in the original order and return the last stage and result. |

## Inputs and return codes

Booleans are `0/1`; `reaped` is false `0`, true `1`, null `2`. `pid` and `left` carry a sign `-1/0/1`. A missing PID is `0`; a tracking exception is `left = -1`. `platform` is POSIX `0`, Windows `1`. `state` and `again` are same/gone/other/unknown `0/1/2/3`; `4` is the scripted exception of the start-ID check. `owned` and `owned_ok` are callback presence and answer. `job_verdict` is the `reaped` code plus `3` for unhandled. `sent` is sent/gone/denied `0/1/2`; `waited` and `killed` are whether the group vanished after waiting. `again` is the recheck right after job-object handling on Windows, or right before SIGKILL on POSIX.

`terminate_plan` returns `3 × stage + reaped code`. Every exit branch in the table is pinned by `ensures`. After job-object handling the false or null verdict carries over.

| Stage | Original lines | Exit branch | Code |
| --- | --- | --- | --- |
| 0 | 121 | PID missing or at most 0 | 2 |
| 1 | 140 | Windows job object confirmed the cleanup | 4 |
| 2 | 145 | Judged a different process | 6, 8 |
| 3 | 147 | Windows: not confirmed as the same process | 9, 11 |
| 4 | 148–152 | Windows taskkill call and retry scheduled | 12, 14 |
| 5 | 155 | POSIX: start ID still unknown after the ownership fix | 17 |
| 6 | 157–158 | Group already gone at SIGTERM time | 19 |
| 7 | 159 | SIGTERM permission denied | 23 |
| 8 | 160 | Group confirmed gone after waiting following SIGTERM | 25 |
| 9 | 163–164 | SIGKILL skipped after the recheck | 29 |
| 10 | 165–168 | Group alive or gone after waiting following SIGKILL | 30, 31 |
| 11 | 169 | Exception handling | 35 |

Combinations the host cannot reach, such as `sent = gone` with a non-positive PID, are not scored. The oracle fills unread inputs with defaults. `captureStartId`, `exists`, `signalGroup`, `groupGone`, `waitGroupGone`, `taskkill`, the Windows job-object helpers, `reapWorkerRun`, tracking release, real signals, waits, logging, timers and the async wiring stay on the host. The Windows retry is observed only up to its scheduling. No gap rows.

## Running

Needs Python 3, Node with `stripTypeScriptTypes`, a built Rust Pruv compiler, Rust and Clang. Put the pinned original at `DIR/src/backend/process-tree.ts`. Set `PRUVC_RS` and `PRUV_CLANG` to point at the tools if needed.

```sh
python3 run.py --lair-copy DIR --perf --rounds 3
```

After verifying and comparing both backends, it checks the 5 mutants built with `--no-verify`. `--seed` and `--random` control the random cases. Timing reports a small L cell per function and an M cell that calls 100k rows in a batch.
