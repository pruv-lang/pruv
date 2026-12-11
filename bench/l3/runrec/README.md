# runrec (LMAP-UM, LMAP-AEO)

Port of Lair `src/backend/run-record.ts` at `fc7754176`. The original delivery, receipt, cross-edit and path
controls are retained. Discovery now runs both scans of `mentionedFiles` in Rust and Pruv, with one shared quota,
ordered deduplication and a final source pass. The comparison checks ordered path/source pairs and every stat probe,
including duplicate probes and probes that fail. `mergeResultFiles` remains outside this slice.

`discovery_host.rs` supplies scripted stat and decode observations, platform path comparisons and extension
classification. The oracle executes pinned `fileKind`, `fileExt`, `viewableResult` and `RESULT_PRIORITY_KINDS`.
`run.py` verifies the SHA-256 of every oracle blob and checks that each extracted fragment is present verbatim.

## Run

```sh
PRUVC_RS=<release pruvc> python3 bench/l3/runrec/run.py                  # structure, cases, mutants
python3 bench/l3/runrec/run.py --only cases|mutants|structure|perf
python3 bench/l3/runrec/run.py --only cases --lair-copy <dir>   # dir holds src/backend/run-record.ts and the other paths in SOURCE_HASHES at fc7754176
```

Performance is opt-in. The inherited `same_line` tuple of option patterns is outside R-6u-1,
so the structural gate precludes a fresh performance run.
