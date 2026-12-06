# JSON array stream splitting

`hand/jsonsplit.rs` and `root.pruv` port the byte scanner in Lair's
`src/backend/migrate/json-array-stream.ts` at `7ef7449c`. That commit has no
caller in `src/`. The ports have the same seven functions, one byte loop and
one event vector per feed. Their structural difference is zero in source.
Pruv adds contracts, loop invariants and proof assertions.

`run.py` builds the Rust harness against rs/rust and rs/llvm. `judge.mjs`
checks all 89 pinned lines against the supplied source, strips TypeScript
syntax and executes the original generator. It compares yields and errors
with each lane and compares the hand and Pruv event and state traces.

```sh
python3 bench/l3/jsonsplit/run.py --lair-copy /path/to/pinned/tree
python3 bench/l3/jsonsplit/run.py --only cases --hand-only --lair-copy /path/to/pinned/tree
```

The copy contains the original relative `src/backend/migrate/json-array-stream.ts`
path. The runner reads from the local Lair checkout at the pinned commit if
`--lair-copy` is omitted. The full run uses an existing Pruv compiler
(`PRUVC_RS` can select it), Rust, LLVM tools and Node. Use `--only mutants`
or `--only perf` to select those runs. Perf reports feed-only smoke medians
for M (one 1 MiB chunk of small elements), L (one 1 MiB chunk containing one
long string), and X (the L input split into 64-byte chunks). There is no
timing gate.

The host handles async iteration, carried Buffer copies, Buffer concatenation,
UTF-8 conversion and JSON.parse. It drops carried buffers on a too-large
event or when a feed ends with overflow set. Both ports emit zero-length
carry ranges when an element spans an empty chunk and the limit permits it.
The ports reset the private size counter on overflow and stop incrementing
it. Nesting depth saturates at 2^62 so increments stay in i64. Reaching that
ceiling would take at least 4 EiB of opening bytes in one element. The
TypeScript depth counter has no explicit cap. LMAPGM-G2 requires a fieldwise
copy between LLVM's plain constructor/read record and the inout record.

`feed` requires `0 <= max_bytes <= 2^40` and a chunk of at most 2^37 bytes
(at most six event words per byte keeps the event vector within the proven
push bound). Contracts also pin the error result (one event, kind 5), the
last event of a closed array (kind 4) and the last event of an open element
that is still being collected (kind 6, ending at the chunk length).

## Perf (PC Linux, REMEAS-2, K=4) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 4 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M | 1.095 (1.067-1.113) | over hand in every run |
| rs/rust | L | 0.956 (0.880-1.008) | noise band (under median) |
| rs/rust | X | 1.012 (1.005-1.171) | over hand in every run |
| rs/llvm | M | 0.938 (0.800-1.013) | noise band (under median) |
| rs/llvm | L | 1.196 (1.126-1.259) | over hand in every run |
| rs/llvm | X | 1.187 (1.174-1.269) | over hand in every run |

## Perf (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, 4 runs from REMEAS-2 (tree 9b1fc918) and 1 run on tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 1.1-16.3 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M | 1.092 (1.067-1.113) | over hand in every run |
| rs/rust | L | 0.965 (0.880-1.008) | noise band (under median) |
| rs/rust | X | 1.010 (0.988-1.171) | noise band (over median) |
| rs/llvm | M | 0.961 (0.800-1.013) | noise band (under median) |
| rs/llvm | L | 1.194 (1.126-1.259) | over hand in every run |
| rs/llvm | X | 1.183 (1.174-1.269) | over hand in every run |

## Perf (PC Linux, REMEAS-8, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 2.5-18.0 at run start (loaded: 3 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M | 1.032 (0.962-1.103) | noise band (over median) |
| rs/rust | L | 0.994 (0.971-1.016) | noise band (under median) |
| rs/rust | X | 1.010 (0.996-1.017) | noise band (over median) |
| rs/llvm | M | 0.937 (0.886-0.984) | at or under hand |
| rs/llvm | L | 1.191 (1.179-1.197) | over hand in every run |
| rs/llvm | X | 1.155 (1.131-1.181) | over hand in every run |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.5-8.4 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M | 1.055 (0.681-1.141) | noise band (over median) |
| rs/rust | L | 1.008 (0.998-1.097) | noise band (over median) |
| rs/rust | X | 0.998 (0.685-1.021) | noise band (under median) |
| rs/llvm | M | 0.971 (0.900-1.053) | noise band (under median) |
| rs/llvm | L | 1.210 (1.191-1.319) | over hand in every run |
| rs/llvm | X | 1.156 (1.144-1.264) | over hand in every run |
