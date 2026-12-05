# Settings-topic decisions

`topic_rows_new` validates the input columns once and stores them in `TopicRows`. `topic_done`
borrows the record. Each lane constructs it once inside each timed round, including the cost of
preparing owned inputs. The ten topic lookups borrow the same record. The sealed record entry uses
the Rust backend. Earlier measurements below describe the previous entry shape.

Ports the decision functions in Lair commit `85998d42` from
`src/logic/settings-topics.ts` and the fixed table in `src/shared/settings-topics.ts`.

- `hand/settopics.rs` is the hand Rust baseline. `root.pruv` is the contract-checked port,
  with `pruv.json` as its build manifest.
- `judge.mjs` pins both TypeScript files byte for byte, asserts the import-only rewrite
  line by line, strips types, and runs the original functions.
- `harness.rs` compares both implementations with the oracle. `run.py` builds with
  the Rust compiler and runs the Rust backend, mutants, and smoke timings.

```sh
python3 bench/l3/settopics/run.py --only cases --random 300
python3 bench/l3/settopics/run.py --only mutants --lair-copy /path/to/lair-snapshot
python3 bench/l3/settopics/run.py --only perf --rounds 3
```

Use a Node release with `node:module.stripTypeScriptTypes` and the repository's Rust
and LLVM toolchain. The driver uses the local Lair checkout at the pinned commit by
default. A `--lair-copy` tree (or a sibling `lair-copy/` under this benchmark) must
contain the two exact source files at their original relative paths. The default
run includes all three modes. Mutants count as killed on a proof rejection or an
oracle mismatch. Tool errors count as failures. Timings are smoke only, owed to
REMEAS-n, with no performance gate.

## Host mapping and behavior

- Codes 0–5 are check, approval, engine, delegation, comfort, and session. A host
  assigns a distinct code from 6 upward to every other nonempty topic string within
  a call. Empty or absent turn topics map to −1. Completion queries use nonempty
  topic strings. IDs are borrowed UTF-8 strings and compare by exact equality.
- Item states are pending (0), applied (1), or other (2). Item end offsets are
  cumulative, nondecreasing, and within the item-state slice. Parallel columns
  have matching lengths. The Pruv entries bound ID vectors and ID lengths below
  one billion. The host supplies the last status code and assistant, origin, and
  stored-topic presence flags.
- The view is packed as `[show_end, current_topic, code, done, current, ...]`.
  It carries the current topic code even if the topic is unknown or hidden. The
  host supplies display labels and text keys using the fixed table.
- The first matching turn ID wins on duplicate IDs. A matching proposal with zero
  items suppresses the completed-review fallback for completion and satisfies
  the no-pending rule for display. The oracle covers both behaviors. The host
  representations above are the known differences.

## Hand and Pruv structure

| Concern | Hand Rust | Pruv |
| --- | --- | --- |
| Turn topic | Forward first-ID search, then backward topic scan | Same scans and borrowed ID comparisons |
| Completion | One proposal pass over matching item ranges, flags, then review fallback | Same ranges, flags, and fallback with range obligations |
| End display | Stored override, proposal pass with early pending exit, then review fallback | Same order and borrowed last ID |
| Topic rows | Fixed table functions, short done-code scan, one reserved output vector | Same table, scan, and reservation |

Smoke cells use 100,000 turns for lookup, 10,000 proposals for completion, and
10,000 calls over a short conversation for view. LMAPEK-P1 and LMAPEN-P1 /
LMAPFB-P1 are candidate performance rows for ID scans and typed-entry costs.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | topic_of_turn (L: 100,000 turns × 10) | 0.970 (0.962-0.990) | at or under hand |
| rs/rust | topic_done (M: 10,000 proposals × 10) | 1.189 (1.181-1.200) | over hand in every run |
| rs/rust | view (M: short conversation × 10,000) | 0.960 (0.951-0.978) | at or under hand |
| rs/llvm | topic_of_turn (L: 100,000 turns × 10) | 1.009 (1.001-1.056) | over hand in every run |
| rs/llvm | topic_done (M: 10,000 proposals × 10) | 1.390 (1.379-1.414) | over hand in every run |
| rs/llvm | view (M: short conversation × 10,000) | 0.903 (0.867-0.934) | at or under hand |
