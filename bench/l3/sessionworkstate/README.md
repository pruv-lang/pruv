# LMAP-AFO · Session work state

This cut ports `BUSY`, `isBusy`, `isWorking` and `isRowWorking` from
`src/renderer/session-working.ts:4–10` at Lair `fc7754176`. The pane badge
uses busy state, the sidebar groups working sessions, and the sidebar row
suppresses progress animation during approval. Timestamp, markup, style and
DOM decisions stay with the caller.

Both native kernels borrow the raw status as UTF-8 and accept scalar presence
and value arguments for `compacting?: boolean` and `delegating?: number`.
Membership is exact and the kernel treats both signed zeros and NaN as false.
The judge sends unclassified status bytes as hex and numbers as IEEE binary64
bits. It compares three Boolean outputs independently. The fixture domain is
UTF-8 text and the declared optional Boolean and numeric types.

```sh
python3 bench/l3/sessionworkstate/run.py
python3 bench/l3/sessionworkstate/run.py --lair-copy /path/to/pinned/lair
```

The judge hashes both full files, including `src/shared/contracts.ts`, before
extracting definitions or status labels. The default run compares fixed
witnesses and 20,000 seeded cases using Node, hand Rust and the proof-checked
release Pruv Rust and LLVM backends. The fixed grid crosses every contract
status and unknown or near-miss strings with absent, false and true compaction
and representative delegating values. Four named source mutants must be
killed. Git mode uses `LAIR_REPO` or `~/Projects/lair`. Set `PRUVC_RS` to a
matching release compiler or let the driver build it.

On a quiet Unix machine, `--bench 9` times each predicate separately in both
compiled lanes. It alternates lane order and prints per-run samples and medians
for elapsed time, allocation count, additional peak heap and whole-process
maximum RSS. Fixture decoding and allocation occur before timing.
