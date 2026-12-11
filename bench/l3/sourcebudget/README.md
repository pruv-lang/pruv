# LMAP-AER · Evidence source budget

This benchmark covers Lair `fc7754176` at `src/backend/source-budget.ts:7–8,11–22`, `src/logic/records.ts:7–9` and `src/shared/i18n/wire.ts:31–34`. The judge verifies the whole blob hashes and executes the cuts. The hand Rust and Pruv consume ordered raw turns and thread bindings. They select the latest matching context, validate its numbers, and produce the budget plus the note and wire arguments.

```bash
python3 bench/l3/sourcebudget/run.py --lair-copy /path/to/lair-copy
```

The external copy preserves the original `src/` paths. Without it, the judge reads the pin from `LAIR_REPO` or `~/Projects/lair`. Fixed fixtures and 20,000 seeded cases compare `chars`, `known`, the exact Korean legacy sentence, and wire key and argument presence and values. Eight controls mutate the executed TypeScript cuts. The locale adapter receives the selected note variant and numeric operands and applies en-US decimal grouping. The wire variant and its operands cross the boundary separately.

Numbers are finite IEEE binary64 values, including signed zero, subnormals and large finite values. Fixtures cross the Rust boundary as exact bit strings. Non-JSON NaN and infinities lie outside the fixture domain. Missing bindings and empty binding maps both have no matching row. The harness validates the entry's engine and account length contract before calling it. The proof-enabled release compiler uses `--trust-callers` for the aggregate entry, whose nested optional-field length checks the host performs.

The hand and Pruv bodies use the same borrowed ordered input records and allocations. `--perf 5` on quiet Linux alternates the hand, Rust and LLVM lanes over three cells. It reports median elapsed time, allocation count (including reallocations), peak live heap added by a call, and process max RSS. Each can be investigated separately from the locale adapter, which is excluded from the timed region.
