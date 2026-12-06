Compiler correctness review of a proof-checked programming language (wrong results, missing tests, spec mismatch). No security work.

# LMAP-ON task operation exchange

This bench compares hand Rust and Pruv with Lair's `src/backend/automation/task-browser.ts` at commit `ea9c703a`. The Node judge asserts the pinned source excerpts, strips imports and types, and runs the original exchange and browser functions in a VM with host fakes. A separate specification supplies the expected verdict for each row (LMAPEU-J1).

The host owns call IDs, queues, waits, transport, timers, abort listeners, and result objects. The port exposes the decisions and numeric values used by that host.

## Entries

| Entry | Lair lines | Result | Default rows |
|---|---:|---|---:|
| `op_mutates` | 66, 79 | Mutation table membership | 217 |
| `op_native` | 118–121 | Native operation table membership | 217 |
| `op_mutating` | 66, 79 | Mutation table membership or wait with an expression | 234 |
| `op_ms` | 68–69, 91 | Call deadline offset in milliseconds | 438 |
| `timer_ms` | 80 | Timer delay in milliseconds, including mutation grace | 676 |
| `call_refusal` | 62–63 | 0 send, 1 no desktop, 2 closing | 204 |
| `cancel_sent` | 23–29 | Sent code after cancellation | 204 |
| `abort_action` | 73–76 | 0 finish with closing and sent false, 3 keep waiting | 202 |
| `timeout_sent` | 77–80 | Sent code after timeout | 202 |
| `receive_accepts` | 56–58 | Result kind, string call ID, and Boolean OK accepted | 208 |
| `receive_sent` | 57–58 | Normalized sent code | 204 |
| `op_refusal` | 113–121 | 0 send, 1 closing, 2 target missing, 3 waiting for a human | 336 |

Booleans use 0 for false and 1 for true. Sent results use 0 for false, 1 for true, and 2 for unknown. The `receive_sent` input kinds 0, 1, 2, and 3 represent true, false, unknown, and other values respectively. Kind 3 exercises both an unexpected string and an omitted field.

Operation codes from 0 through 14 are read, click, fill, press, goto, screenshot, handoff-show, evaluate, fetch, wait, windows, clipboard, hotkey, cookies, and clear-site-data. The fixed sweep also covers -1 and 15, every applicable Boolean combination, and timeout values of 0, 1, 1000, 30000, 59999, 60000, and 1000000000 milliseconds. A seeded xorshift32 sweep adds 2,400 rows by default, including explicit timeouts across the supported range.

The VM records the posted deadline against a fixed clock, fires the captured timers manually, and observes result settlement after abort and receive. Cancellation is exercised from inside the sender before the wait is marked posted and after the sender returns. Native operation membership is observed by calling the browser without a target.

## Run the Node judge

Use a Node version that provides `stripTypeScriptTypes`.

```sh
cd bench/l3/taskopex
node judge.mjs --generate
node judge.mjs --lair-copy lair-copy cases.json cases.txt
```

Generation accepts an optional output path, seed, and seeded row count in that order. The judge defaults to the pinned commit in the local Lair repository when `--lair-copy` is omitted. It emits `ts<TAB>spec<TAB>-` verdicts and can write the matching harness inputs to the second positional path. The harness emits `hand<TAB>pruv` in the same order. The local Lair copy agreed with the specification on all 3,342 default rows.

## Run the compiled lanes

Run from the repository root in the Linux bench environment.

```sh
python3 bench/l3/taskopex/run.py --only cases --lair-copy bench/l3/taskopex/lair-copy
python3 bench/l3/taskopex/run.py --only mutants --lair-copy bench/l3/taskopex/lair-copy
python3 bench/l3/taskopex/run.py --only perf --rounds 11 --cells S,R,M
```

The runner checks function names and order, compares the rs/rust and rs/llvm case lanes, and exercises exact-string mutants on rs/rust. A mutant is killed when compilation or verification rejects it or a case verdict differs. The runner writes generated artifacts under `work/`.

Cells S and R run fixed operation lists through `timer_ms` and `op_refusal` respectively (LMAPJE-P1 family smoke checks). Cell M sums `op_ms`, `timer_ms`, and `op_refusal` over 100,000 seeded states. The harness checks sums for both lanes and records median nanoseconds and allocations per round. The runner reports the Pruv-to-hand timing ratio.

## Results

Base `0a654737`, Lair `ea9c703a`. Smoke, PC Linux.

- Cases: 3,342 on rs/rust and rs/llvm, 0 mismatches.
- Mutants: 15 of 15 killed by compile/verify rejection, 0 survived.
- Smoke performance (11 rounds, Pruv/hand, allocations 0/0): rs/rust S 1.070, R 1.000, M 0.835; rs/llvm S 0.949, R 1.000, M 0.986. rs/rust S is over 1.0x: smoke only, owed to REMEAS-n.
