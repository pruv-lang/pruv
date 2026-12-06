# Navseek

Pruv and hand Rust implementations of session-history decisions from Lair
commit `8bd72631`. The benchmark covers recording, directional targets,
request deduplication, seek clamping, candidate grouping, retry and focus,
and ordered session ID deduplication. The harness owns probe state and
updates occupancy after each application.

```sh
export PRUVC_RS=/path/to/prebuilt/pruvc
python3 bench/l3/navseek/run.py --lair-copy bench/l3/navseek/lair-copy
python3 bench/l3/navseek/run.py --only cases --hand-only
```

The default oracle source is loaded with `git show` from the original Lair
checkout. Node must provide `module.stripTypeScriptTypes`. Pruv lanes use
the shared Rust and LLVM drivers. Set `PRUV_CLANG` if LLVM linking needs a
specific Clang. Use `--only cases|mutants|perf`, `--seed`, `--random`, and
`--rounds` to select case generation and timing runs. Generated files stay
under `work/`. Seven mutations run on rs/rust. The timing smoke test alternates
hand and Pruv across rounds for five cells. The tiny record cell can expose
an rs/llvm call overhead gap (LMAPJE-P1).

- KD-1. The host supplies integer milliseconds. The oracle fixture
  distinguishes a fractional 149.2 ms interval from its integer-clock
  counterpart at 150 ms.
- The `Math.max` in `recordNav` is redundant because the cursor is at or
  beyond the history base.
- `collect_wants` proves viable in-range positions, non-emptiness when the
  range contains a viable entry, and the first viable traversal position.
  Grouping order, uniqueness, and completeness are checked by the oracle.
- `nav_ids` proves bounds, increasing positions, and the initial position.
  First-occurrence set semantics are checked by the oracle.
- LMAPGS-E1 limits calls to loop functions in postconditions. Pruv also
  lacks `sort_by` and restricts `Vec<String>` element use to direct
  function arguments and string comparisons through `vec_get`. R-6p-5
  requires i64 indexing at Pruv vector access sites. Both implementations
  walk with usize positions, and hand Rust indexes slices directly.
