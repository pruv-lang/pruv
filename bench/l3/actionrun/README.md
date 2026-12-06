# Action runner judgements

Port of the pure judgements in `src/backend/automation/action-runner.ts` at Lair `ea9c703a`. Hand Rust is `hand/actionrun.rs`, Pruv is `root.pruv`. The Node judge (`judge.mjs`) builds `lair.ts` from the pinned file (stub header, then the exact source lines, hash-asserted piece by piece) and drives the real `pump` / `launch` / `settle` / `stop` / `comeBack` / `commit` / `closeUnsaved` / `runTrace` code with fake deps and fake timers, then classifies the observed calls into each entry's code table. Both back ends (rs/rust, rs/llvm) are compared with hand Rust and the judge.

## Pieces (Lair lines)

| Entries | Lair lines |
|---|---|
| `note_max`, `retry_later_ms`, `trace_steps`, `manual_cause`, `run_cause`, `cut_units`, `note_cut` | constants, 38, 190, 238, 288 |
| `trace_plan`, `trace_start`, `trace_n` (runTrace) | 27-43 |
| `commit_plan`, `commit_report` | 137-162 |
| `close_unsaved_plan` | 163-174 |
| `pump_gate`, `pump_hold`, `pump_ready`, `pump_head` | 175-211 |
| `arm_plan` | 213-224 |
| `launch_ready`, `launch_head`, `launch_tail`, `launch_keep`, `run_result`, `crash_keep`, `crash_attempts`, `finally_plan` | 226-285 |
| `settle_exhausted`, `settle_kind`, `settle_state`, `retry_after_ms`, `first_differs`, `failed_step_n`, `judge_mask` | 286-346 |
| `stop_plan`, `gen_bump` | 347-361 |
| `come_back_verdict` (comeBack), rerun | 363-381 |
| `fold_pump`, `fold_settle`, `fold_both` (M), `fold_sequence` (L) | bench folds only, no Lair counterpart |

Code tables (hand doc comments): event state 0 pending / 1 waiting / 2 closed; script result 0 unchanged / 1 done / 2 judge / 3 human / 4 retry; run cause 0 time / 1 resume / 2 boot / 3 manual; run record 0 ok / 1 fail / 2 timeout. Flags that Lair keeps in objects go out as one `i64` mask (bits documented per entry); bool-arg families are not worked around (LMAPJE-P1). Trace and judge-evidence text stays on the host (LMAPIW-P1).

`cut_units` and `unit_width` are copied unchanged from `bench/l3/chainstop`.

The host keeps: timers, the slot / epoch / cache / dryRun maps, `AbortController`, the deps object, `taskOpsExchange`, `guard`, `changed()`, engine IO and every `Date` call (it passes milliseconds as numbers; `Date.parse` NaN is mapped to 0 by the host).

Hand Rust walks bytes as `u8` / `usize`, never widened to `i64` (LMAPHE-S1).

Known difference (KD): a UTF-16 cut inside a surrogate pair leaves a lone high surrogate in TS; the port stops before the code point. The judge records the hand UTF-8 offset for those rows and prints their number on stderr (`kd rows`, 170 at seed 1).

## Running

Pass a folder with the pinned `action-runner.ts` (or `src/backend/automation/action-runner.ts`); keep it untracked and delete it afterwards.

```sh
python3 run.py --lair-copy .lair-copy
python3 run.py --only structure
python3 run.py --only hand --lair-copy .lair-copy
python3 run.py --only cases --lair-copy .lair-copy --backend llvm
python3 run.py --only mutants --lair-copy .lair-copy
ACTIONRUN_PC_LINUX=1 python3 run.py --only perf --rounds 5 --reps 20
```

Structure check: function names in order and `while` count equal between hand and Pruv (44 functions, 6 loops). 28 mutants (orders, `>` vs `>=`, `+ 1`, caps, code maps, masks, id compares) must each be killed by a proof failure or a judge difference. Perf cells: `fold_both_M`, `fold_sequence_L`, `pump_head_tiny`, `settle_kind_tiny`; smoke only.
