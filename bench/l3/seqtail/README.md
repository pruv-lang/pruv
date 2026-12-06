# Terminal sequence tail

Port of `lastIntroducer`, `sequenceDone`, and `nextTail` from
`src/terminal/model-worker.ts` at Lair commit `8bd72631`. Worker messages,
the xterm model, colours, and the host's models map stay in Lair.

| Function | Hand Rust and Pruv structure |
| --- | --- |
| `tail_max`, `c1_kind`, `bmp_width` | Scalar constants and direct byte comparisons. |
| `last_introducer` | Borrow the UTF-8 bytes and scan backward with a `usize` cursor. Return the ESC or C1 lead-byte offset as `i64`. |
| `sequence_done` | Read the first scalar width and kind, then scan the borrowed body bytes for the kind's terminator. |
| `over_limit` | Skip the scan at or below 65,536 bytes. Otherwise count UTF-16 units with `usize` from lead bytes, adding one extra unit for astral scalars. |
| `next_tail` | Inspect a borrowed data suffix and copy it once if kept. With no new introducer and a pending tail, reserve once and append each input once. Empty results use an empty builder. |

`root.pruv` proves that `last_introducer` returns the last matching byte or
`-1`, and that any returned offset is a UTF-8 boundary. `sequence_done`
pins empty input and valid single BMP or astral scalars. The prover does not
infer UTF-8 validity from byte length alone in these obligations, so the
single-scalar contracts state the lead-byte classes explicitly. `next_tail`
bounds the output by the inputs and pins the exact one-byte ESC and preserved
one-byte ASCII cases. Its combined input bound is the Pruv String builder's
`2^40` byte limit.

Known difference (KD): JS permits lone UTF-16 surrogates. Rust and Pruv
`str` represent Unicode scalar values. The judge admits only UTF-8
round-trippable inputs.

Run from this directory with Python, Node, rustc, clang, and an installed
`pruvc-rs` compiler:

```sh
python3 run.py --lair-copy /path/to/lair-copy
```

The copy must contain `src/terminal/model-worker.ts`. Without the flag, the
driver reads the pinned file with `git show` from
`/Users/spica4345/Projects/lair`. Set `PRUVC_RS` to override compiler
discovery and `PRUV_CLANG` to select clang. The Node judge checks each
extracted source line against its pin before stripping type annotations.

The default run checks hand Rust and both verified backends against the
oracle, runs four mutants per backend, and alternates hand and Pruv timing
for M (unfinished OSC), L (long chunk without an introducer), and L with
an existing tail. It reports time per call without a performance gate.
`--only hand|cases|mutants|perf` selects a subset. Temporary outputs stay
under this directory and are removed on exit.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | next_tail M | 0.957 (0.957-0.958) | at or under hand |
| rs/rust | next_tail L | 1.008 (0.993-1.024) | noise band (over median) |
| rs/rust | next_tail L+previous | 1.030 (1.021-1.036) | over hand in every run |
| rs/llvm | next_tail M | 0.955 (0.864-0.957) | at or under hand |
| rs/llvm | next_tail L | 1.079 (1.073-1.092) | over hand in every run |
| rs/llvm | next_tail L+previous | 1.516 (1.500-1.552) | over hand in every run |
