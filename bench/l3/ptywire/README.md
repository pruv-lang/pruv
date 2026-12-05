# Hidden PTY wire

This L3 benchmark ports the validation and classification in Lair commit
`85998d42`. The oracle uses the whole `src/logic/hidden-pty-wire.ts` module and
`HIDDEN_PTY_ID` at line 102 of `src/shared/terminal-protocol.ts`. Object copies
and environment map handling belong to the host.

- `hand/ptywire.rs` is the hand-written Rust baseline. `root.pruv` uses the same
  borrowed inputs and loops, with no allocation in either port.
- `id_ok`, `request_verdict`, `command_code`, `event_code`, and `keeps_reason`
  return only validation results or classification codes.
- `judge.mjs` checks the pinned source line by line and executes the asserted
  TypeScript bodies without importing the application. It constructs JS values
  and derives host inputs for `harness.rs`, including type flags and the string
  arguments. UTF-8 encoding replaces lone surrogates with U+FFFD, preserving
  the UTF-16 unit count used for the length checks.
- `run.py` compares both compiled backends and the hand baseline against Node,
  tests four mutations, and alternates the measurement order each round.

## Run

Use Python 3, Node 22.13 or newer, a release build of `pruvc-rs`, `rustc`,
and a clang compatible with the LLVM output. Set `PRUVC_RS` or `PRUV_CLANG`
to select tools explicitly.

```sh
LAIR=/path/to/lair python3 bench/l3/ptywire/run.py
python3 bench/l3/ptywire/run.py --lair-copy /path/to/pinned-copy
python3 bench/l3/ptywire/run.py --only cases
python3 bench/l3/ptywire/run.py --only mutants
python3 bench/l3/ptywire/run.py --smoke --rounds 2
```

For `--lair-copy`, place both complete files from `85998d42` under their
original `src/` paths in that folder. The driver stages them locally and the
judge uses only the staged files. The performance smoke measures one million
starts with a few arguments, 100,000 writes of 64 KiB, and 100,000 starts with
64 arguments of 4096 bytes. Fixture construction is outside the timings.

## Language notes

The Pruv argument loop passes `vec_get::<String>` directly to the borrowed
string parameter. Loop variables are declared once. There is no `forall`
`requires` over vector element lengths (LMAPGH-P1/LMAPGE-P1) or runtime
`string_eq` precondition. The contracts use byte predicates and counts instead
of calling loop functions (LGCF-E1) or referring to private functions from
public contracts. Neither port needs branch-local static text bindings.

Both backend cells are enabled. The default seed produced 4,235 cases with
zero differences in the hand baseline and in both compiled backends. All four
mutations were rejected by the verifier.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | start M | 1.158 (1.148-1.163) | over hand in every run |
| rs/rust | write L | 1.027 (1.021-1.048) | over hand in every run |
| rs/rust | start L | 1.171 (1.088-1.342) | over hand in every run |
| rs/llvm | start M | 1.455 (1.437-1.466) | over hand in every run |
| rs/llvm | write L | 1.354 (1.326-1.401) | over hand in every run |
| rs/llvm | start L | 1.418 (1.393-1.475) | over hand in every run |
