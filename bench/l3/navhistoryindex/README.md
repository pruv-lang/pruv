# LMAP-AKA — Relative navigation-history index

`history_index(active: i64, displacement: i64) -> i64` adds a signed offset
to the active index. The contract covers exactly the pairs whose mathematical
sum fits in `i64`, including negative results. The hand leaf is one addition
with no branches, scans, copies, or allocations. Pruv uses the same signature
and addition. Both verified native lanes trust the harness precondition.

The browser owns history traversal, direction and step, record identity,
offset validation, redaction and navigation. The judge switches only the two
index additions. For safe integer operands and a safe integer sum it can use
the native result. Other expressions, including a negative-zero result, keep
the original JavaScript value or exception. This preserves the order of
active-index reads, validation, length checks and navigation. The host
translation adapter returns message keys and the synthetic host has an empty
provider-key registry. It runs the pinned URL, title and diagnostic masking
code. The limit is pinned from the original import.

Run `python3 run.py --lair-repo /path/to/lair`, or pass `--lair-copy /path/to/pinned-tree`
with the original `src/` paths. Set `GROK_TS_TRANSPILER` to an installed TypeScript
module when it is outside Node's module search path. The full source digest
is checked before the judge loads the module. Cases compare complete results
and ordered host calls. Prepared scalar fixtures and their checksums are
separate from history traversal. Only pass `--smoke-reviewed` after reviewing
emitted structure against the hand leaf.
