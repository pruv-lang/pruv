# LMAP-QR reap and start facts

Pure decisions from the pinned Lair **5f14b25b** copy in `work/lmapqpqqqr/lair`.

| Entry | Source and host boundary |
| --- | --- |
| `judge_reap` | `src/backend/win-job.ts:144–155`. Missing input maps to empty at the host boundary. Only unconfirmed and indeterminate verdicts exist. The Lair comment explains that descendants whose parent exited before job assignment can escape detection even with a clean tree and zero unbound processes. |
| `stat_start_tick` | `src/backend/command-supervisor.ts:190–197`. A reverse search finds the last closing parenthesis. A forward walk finds space-delimited index 19, preserving empty tokens and returning a byte range into the original text. |
| `start_id` | `command-supervisor.ts:198–205`. Host query errors, ECMAScript trimming, Windows ASCII decimal ticks and nonempty ps output produce either a missing result or a borrowed byte range. |
| `hold_fields` | `command-supervisor.ts:180–183, 310–316, 322`. The host strips one leading BOM and parses JSON. It passes strict-true, numeric-code and error-presence facts and retains the original payload values. |
| `result_body` | `command-supervisor.ts:212–227`. The record selects write suppression, the optional localization field and the clean alias. When writing, the host emits `delegationId, attempt, code, signal, reaped, clean, truncated, tail, fileError, [fileErrorI18n], finishedAt, stopReason` in order, with null defaults for absent attempt, file error and stop reason. The host supplies the timestamp, serializes JSON and writes the file. |
| `ladder_plan` | `command-supervisor.ts:12–16, 152–177`. A typed plan encodes actions and wait budgets from phase observations. Windows closes stdin before observing child liveness and finishes with taskkill or the hold verdict. Unix observes group liveness before TERM, after its wait, and at the final check. The host executes actions and polls until the deadline or an early exit. |

Both implementations borrow text, walk bytes as `u8` with `usize` positions, and allocate no product output. Packet encoding is confined to the harness. Platform queries, file I/O, host JSON serialization, process operations and timers stay with the host.

From the repository root:

```sh
python3 bench/l3/reapstart/run.py --only cases --lair-copy work/lmapqpqqqr/lair
python3 bench/l3/reapstart/run.py --only mutants --lair-copy work/lmapqpqqqr/lair
python3 bench/l3/reapstart/run.py --only perf --rounds 7 --lair-copy work/lmapqpqqqr/lair
```

The pinned copy is the default. Use Node with `stripTypeScriptTypes`, Rust, the Pruv compiler and clang. Set `PRUVC_RS` to select a compiler binary. When the normal repo binary is absent, the runner builds into the ignored bench scratch directory. The judge checks source excerpt hashes before executing those excerpts with deterministic host fakes. LLVM linking uses the repository's `llvm_lto.bench_link_args`.

The smoke reports per-cell medians from alternating hand and Pruv processes. The result-file cell measures policy selection with a 1 MiB borrowed tail held by the host. JSON serialization and disk I/O are outside that measurement. RSS is the process high-water mark, including the harness and any touched input pages.
